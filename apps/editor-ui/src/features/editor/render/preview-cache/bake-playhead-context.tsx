"use client";

/**
 * preview-cache/bake-playhead-context.tsx
 *
 * During a V1 or V2 bake we mount an offscreen `<Composition>` and drive
 * the playhead from a context instead of the live `engineStore.ui.playheadTime`.
 *
 * Why: the live editor's engine playhead must stay exactly where the
 * user put it (timeline position, scrub, etc.). Driving it from the
 * bake would stutter the live view and the timeline ruler.
 *
 * The hidden `Remotion` `Player` advances the bake playhead through
 * `setBakePlayhead(ms)`. The `Composition` tree reads it via
 * `useBakePlayhead()` and substitutes it for the engine playhead.
 *
 * Outside a bake, the context is `isBaking: false` and `useBakePlayhead`
 * returns the live engine playhead, preserving current behavior.
 */

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useEngineSelector } from "../../engine/engine-provider";

export interface BakePlayheadValue {
  isBaking: boolean;
  bakePlayheadMs: number;
  setBakePlayhead: (ms: number) => void;
}

const BakePlayheadContext = createContext<BakePlayheadValue>({
  isBaking: false,
  bakePlayheadMs: 0,
  setBakePlayhead: () => undefined,
});

export const BakePlayheadProvider: React.FC<{
  initialMs?: number;
  children: React.ReactNode;
}> = ({ initialMs = 0, children }) => {
  const [bakePlayheadMs, setMs] = useState(initialMs);
  const setBakePlayhead = useCallback((ms: number) => setMs(ms), []);
  const value = useMemo(
    () => ({ isBaking: true, bakePlayheadMs, setBakePlayhead }),
    [bakePlayheadMs, setBakePlayhead],
  );
  return (
    <BakePlayheadContext.Provider value={value}>
      {children}
    </BakePlayheadContext.Provider>
  );
};

/**
 * Inside a bake, returns the bake playhead.
 * Outside a bake, returns the live engine playhead.
 */
export function useBakePlayhead(): number {
  const ctx = useContext(BakePlayheadContext);
  const live = useEngineSelector((s) => s.ui?.playheadTime ?? 0);
  return ctx.isBaking ? ctx.bakePlayheadMs : live;
}

export function useIsBaking(): boolean {
  return useContext(BakePlayheadContext).isBaking;
}

export function useSetBakePlayhead(): (ms: number) => void {
  return useContext(BakePlayheadContext).setBakePlayhead;
}

/**
 * A version of `useBakePlayhead` that does NOT subscribe to the engine
 * store. Use this inside a bake host to avoid React reconciliation work
 * on engine playhead changes from the live editor.
 */
export function useBakePlayheadIsolated(): number {
  return useContext(BakePlayheadContext).bakePlayheadMs;
}

/** Imperative handle for hosts that don't want React re-renders. */
export interface BakePlayheadHandle {
  set: (ms: number) => void;
  get: () => number;
}

export function useBakePlayheadHandle(): BakePlayheadHandle {
  const msRef = useRef(0);
  const setMs = useSetBakePlayhead();
  useEffect(() => {
    msRef.current = useBakePlayheadIsolated();
  });
  return {
    set: (ms) => {
      msRef.current = ms;
      setMs(ms);
    },
    get: () => msRef.current,
  };
}
