/**
 * player/playhead-context.tsx
 *
 * Ref-based playhead context for the live Composition tree.
 *
 * A single RAF loop reads from the engine store, updates the shared
 * ref, AND triggers a re-render via setTick.  This avoids the
 * previous two-loop architecture (provider + consumer) which caused
 * unsynchronized double-renders per frame.
 */
import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { engineStore } from "../engine/engine-core";
import { livePlayheadRef } from "./live-playhead";
import { trackRaf, untrackRaf } from "./playback-resource-counters";
import { dbg, tickFrame } from "../utils/debug-logger";
import { rafMonitor } from "../render/raf-monitor";
import { diagnostics, DiagLevel } from "../render/diagnostics";

/**
 * Module-level flag that gates the per-frame setTick() call.
 * When true, the RAF loop still runs (to keep the ref current) but
 * does NOT call setTick, so the Composition tree is not re-rendered.
 * The player sets this when the cached overlay is active and the live
 * Remotion tree doesn't need to paint.
 */
const skipLiveRenderRef = { current: false };

/**
 * When BOTH skipLiveRenderRef is true AND nothing is playing, the
 * RAF loop goes fully idle (no requestAnimationFrame, no store reads,
 * no logging).  Two module-level refs coordinate the idle/wake cycle:
 *   - idleUnsub: the engine store unsubscribe while idle
 *   - wakeLoop: called by setSkipLiveRender to force-wake the loop
 */
let idleUnsub: (() => void) | null = null;
let wakeLoop: (() => void) | null = null;

export function setSkipLiveRender(skip: boolean): void {
  const wasSkipping = skipLiveRenderRef.current;
  skipLiveRenderRef.current = skip;
  // If we were skipping and now we're not, wake the idle loop
  // immediately (the store subscription may not fire in time).
  if (wasSkipping && !skip && idleUnsub) {
    idleUnsub();
    idleUnsub = null;
  }
}

export interface LivePlayheadRef {
  current: number;
}

const LivePlayheadContext = createContext<LivePlayheadRef>({ current: 0 });

/**
 * Mount once near the root of the player. Starts a single RAF loop
 * that mirrors engineStore.ui.playheadTime into the ref and triggers
 * one re-render per animation frame via setTick.
 */
export const LivePlayheadProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const ref = useRef<LivePlayheadRef>({ current: 0 });
  // Expose a setTick that consumers can use to trigger re-renders.
  const setTickRef = useRef<((n: number) => void) | null>(null);

  useEffect(() => {
    let raf = 0;
    let tick = 0;
    let lastLogTime = 0;
    let frameCount = 0;
    let lastFrameMs = 0;
    let cancelled = false;

    // Frame skip summary counters (in-memory, 1-sec summary)
    let skipCount = 0;
    let skipTotalGapMs = 0;
    let skipMaxGapMs = 0;
    let skipLastGapMs = 0;
    let summaryStartTime = performance.now();

    dbg("raf", `LivePlayheadProvider: Starting RAF loop`);
    const frameEnd = rafMonitor.startFrame("live-playhead", DiagLevel.VERBOSE, 33);

    const loop = () => {
      if (cancelled) return;

      // ── Idle gate ──────────────────────────────────────────────
      // When the cached overlay is active (skipLiveRender) AND
      // nothing is playing, the loop has no work: setTick is gated,
      // the ref value is not consumed, and logging is noise.
      // Stop the RAF and subscribe to the engine store so we wake
      // when either condition changes.
      const isPlaying = engineStore.getState().ui?.isPlaying ?? false;
      if (skipLiveRenderRef.current && !isPlaying) {
        dbg("raf", `LivePlayheadProvider: Going IDLE (cached + paused)`);
        const unsub = engineStore.subscribe(() => {
          const ip = engineStore.getState().ui?.isPlaying ?? false;
          if (!skipLiveRenderRef.current || ip) {
            dbg("raf", `LivePlayheadProvider: WAKING from idle`);
            unsub();
            idleUnsub = null;
            raf = trackRaf(requestAnimationFrame(loop));
          }
        }, { skipPlayhead: true });
        idleUnsub = unsub;
        return; // Stop the loop — no more requestAnimationFrame
      }

      // During playback the live drivers write livePlayheadRef every frame
      // (frame-accurate, independent of the throttled store write) so the
      // Remotion-rendered compositor stays smooth at 30–60fps. When paused /
      // stepping there is no Remotion render driving the tree, so mirror the
      // store value (which scrub/seek update) instead.
      const ms = isPlaying
        ? livePlayheadRef.current
        : (engineStore.getState().ui?.playheadTime ?? 0);
      if (ref.current.current !== ms) {
        ref.current.current = ms;
      }
      // Trigger one re-render per frame for consumers that need it.
      // Skip when the cached overlay is active — the live Remotion
      // tree doesn't need to repaint, so forcing re-renders is waste.
      tick = (tick + 1) & 0xffff;
      // During active playback Remotion's <Player> already re-renders the
      // Composition tree every frame via useCurrentFrame(). Calling setTick
      // here too would add a SECOND full-tree render per RAF (~60Hz) on top
      // of Remotion's (~30Hz) — the redundant render source that saturates
      // the main thread at cuts (sustained 54-86ms FRAME SKIP clusters,
      // playSync spikes). Remotion is the single render authority while
      // playing. When paused/stepping there is no Remotion render driving the
      // tree, so keep setTick there to reflect playhead moves immediately.
      if (!skipLiveRenderRef.current && !isPlaying) {
        setTickRef.current?.(tick);
      }
      raf = requestAnimationFrame(loop);
      frameEnd();

      // Increment global frame counter
      frameCount++;
      tickFrame();

      // Detect frame skips — accumulate into 1-sec summary
      const now = performance.now();
      if (lastFrameMs > 0) {
        const delta = now - lastFrameMs;
        if (delta > 40) {
          // More than ~1 frame at 30fps — count as a skip
          skipCount++;
          skipTotalGapMs += delta;
          skipLastGapMs = delta;
          if (delta > skipMaxGapMs) skipMaxGapMs = delta;
        }
      }
      lastFrameMs = now;

      // Emit frame-skip summary every 1 second
      const elapsed = now - summaryStartTime;
      if (elapsed >= 1000 && skipCount > 0) {
        diagnostics.emit("frame-skip-summary", {
          skipCount,
          avgGapMs: (skipTotalGapMs / skipCount).toFixed(1),
          maxGapMs: skipMaxGapMs.toFixed(1),
          lastGapMs: skipLastGapMs.toFixed(1),
          windowMs: elapsed.toFixed(0),
        });
        skipCount = 0;
        skipTotalGapMs = 0;
        skipMaxGapMs = 0;
        skipLastGapMs = 0;
        summaryStartTime = now;
      } else if (elapsed >= 1000) {
        // No skips in this window — reset timer
        summaryStartTime = now;
      }

      // Throttled status log every 2 seconds
      if (now - lastLogTime > 2000) {
        lastLogTime = now;
        dbg("raf", `LivePlayheadProvider: RAF loop alive`, {
          frames: frameCount,
          playheadMs: ms.toFixed(1),
          tick,
        });
      }
    };

    wakeLoop = () => {
      if (cancelled) return;
      raf = trackRaf(requestAnimationFrame(loop));
    };
    raf = trackRaf(requestAnimationFrame(loop));
    return () => {
      cancelled = true;
      wakeLoop = null;
      // Clean up idle subscription if we're killed while idle
      if (idleUnsub) {
        idleUnsub();
        idleUnsub = null;
      }
      dbg("raf", `LivePlayheadProvider: Stopping RAF loop`, { frames: frameCount });
      untrackRaf(raf);
      cancelAnimationFrame(raf);
    };
  }, []);

  return (
    <LivePlayheadContext.Provider value={ref.current}>
      <SetTickProvider setTickRef={setTickRef}>
        {children}
      </SetTickProvider>
    </LivePlayheadContext.Provider>
  );
};

/**
 * Internal helper to wire the setTick ref from the provider to
 * consumers.
 */
const SetTickProvider: React.FC<{
  setTickRef: React.MutableRefObject<((n: number) => void) | null>;
  children: ReactNode;
}> = ({ setTickRef, children }) => {
  const [tick, setTick] = useState(0);
  void tick;
  useEffect(() => {
    setTickRef.current = setTick;
    return () => { setTickRef.current = null; };
  }, [setTickRef, setTick]);
  return <>{children}</>;
};

/**
 * Returns the latest playhead ms AND forces a single re-render per
 * animation frame. Use this for components that need to redraw each
 * frame (CompositionInner, text overlay, etc.).
 *
 * The provider's RAF loop already calls setTick on SetTickProvider,
 * which triggers a re-render of the entire tree. Consumers just need
 * to read the ref value — no additional polling loop needed.
 */
export function useLivePlayheadMs(): number {
  const ref = useContext(LivePlayheadContext);
  // The provider's RAF loop calls setTick on SetTickProvider, which
  // re-renders the entire subtree. No per-consumer RAF loop needed.
  return ref.current;
}

/**
 * Returns the ref object without subscribing to re-renders. Use this
 * for hot-path consumers that only need a synchronous read of the
 * current playhead (e.g. transform-override-context reads).
 */
export function useLivePlayheadRef(): LivePlayheadRef {
  return useContext(LivePlayheadContext);
}