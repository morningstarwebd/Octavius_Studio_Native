"use client";

/**
 * timeline/scroll-sync.ts
 *
 * External store for the timeline's horizontal scroll position.
 *
 * scrollLeft used to live in Timeline root React state: every scroll event
 * re-rendered the entire Timeline (all clips, lanes, transitions) at wheel
 * speed. Scrolling itself is browser-native; only a handful of overlay
 * LEAVES actually need the value (playhead offset, ruler, markers layer,
 * preview-cache bar). They subscribe (see ScrollAwareOverlay in timeline.tsx)
 * and re-render alone; the root never re-renders for scrolling.
 *
 * The current value is also readable synchronously via timelineScrollSync.get()
 * from inside event handlers, where render-time state would be stale.
 */

type Listener = () => void;

let current = 0;
const listeners = new Set<Listener>();

function notify(): void {
  for (const l of listeners) l();
}

export const timelineScrollSync = {
  /** Current scrollLeft — safe to read synchronously (event handlers, rAF). */
  get(): number {
    return current;
  },
  /** Write a new scrollLeft and notify leaf subscribers. No-op if unchanged. */
  set(value: number): void {
    if (value === current) return;
    current = value;
    notify();
  },
  subscribe(listener: Listener): () => void {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  },
};
