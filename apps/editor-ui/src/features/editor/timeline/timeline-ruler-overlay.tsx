/**
 * timeline-ruler-overlay.tsx
 *
 * Isolated overlay components that decouple playhead and horizontal scroll
 * re-renders from the main Timeline root.
 */

import React, { useSyncExternalStore } from "react";
import { useEnginePlayhead } from "../engine/engine-provider";
import { timelineScrollSync } from "./scroll-sync";

/** Subscribes to live playhead — isolated so playhead ticks don't rerender the full Timeline */
export const TimecodeDisplay: React.FC = () => {
  const playheadTime = useEnginePlayhead();
  const t = Math.max(0, Math.floor(playheadTime));
  const m = Math.floor(t / 60000);
  const s = Math.floor((t % 60000) / 1000);
  const ml = t % 1000;
  return (
    <div
      className="shrink-0 border-b border-[rgba(255,255,255,0.05)] bg-[#14141A] flex items-center justify-center"
      style={{ height: 28 }}
    >
      <span className="text-[10px] font-mono text-zinc-400 tracking-wider select-none">
        {`${m.toString().padStart(3, "0")}:${s.toString().padStart(2, "0")}:${ml.toString().padStart(3, "0")}`}
      </span>
    </div>
  );
};

/**
 * Overlay leaf that re-renders ONLY on horizontal scroll. The scroll value
 * lives in the external scroll-sync store (see scroll-sync.ts), so scrolling
 * never touches the Timeline root — this wrapper and its render-prop child
 * are the only things that update, keeping scroll at browser-native speed.
 */
export function ScrollAwareOverlay({
  child,
}: {
  child: (scrollLeft: number) => React.ReactNode;
}) {
  const scrollLeft = useSyncExternalStore(
    timelineScrollSync.subscribe,
    timelineScrollSync.get,
    timelineScrollSync.get,
  );
  return <>{child(scrollLeft)}</>;
}
