"use client";

import { createContext, useCallback, useContext, useMemo, useRef, useState } from "react";
import type { Transform } from "../engine/engine-core";

type TransformOverridesRef = React.MutableRefObject<Map<string, Partial<Transform>>>;

const TransformOverrideContext = createContext<TransformOverridesRef | null>(null);
const TransformOverrideVersionContext = createContext(0);

/**
 * Provides a ref-based map for keyframe-driven transform overrides.
 *
 * During playback, useKeyframePlayback writes per-clip transform patches
 * into this map. BaseSequence reads from it and merges on top of
 * item.transform when building CSS styles.
 *
 * Writes do NOT trigger React re-renders (the map lives in a ref — the RAF
 * loop stays off the React scheduling path). A companion VERSION context is
 * bumped by the driver ONLY while paused (scrub / keyframe edits); player
 * items subscribe to it so paused preview updates repaint instantly.
 */
export function TransformOverrideProvider({ children }: { children: React.ReactNode }) {
  const ref = useRef<Map<string, Partial<Transform>>>(new Map());
  const [version, setVersion] = useState(0);
  const bump = useCallback(() => setVersion((v) => v + 1), []);
  const bumpRef = useRef(bump);
  bumpRef.current = bump;
  // Expose the stable bump through the same hook pair used by the driver.
  const bumpApi = useMemo(() => () => bumpRef.current(), []);
  return (
    <TransformOverrideContext.Provider value={ref}>
      <TransformOverrideVersionContext.Provider value={version}>
        <TransformOverrideBumpContext.Provider value={bumpApi}>
          {children}
        </TransformOverrideBumpContext.Provider>
      </TransformOverrideVersionContext.Provider>
    </TransformOverrideContext.Provider>
  );
}

/**
 * Returns the mutable ref map for transform overrides.
 * Returns null when called outside a TransformOverrideProvider
 * (e.g. during server rendering or in tests).
 */
export function useTransformOverrides(): TransformOverridesRef | null {
  return useContext(TransformOverrideContext);
}

/**
 * Re-render subscription: changes when the driver bumps override data while
 * paused. Combine with useTransformOverrides() in components that render
 * from the override map.
 */
export function useTransformOverridesVersion(): number {
  return useContext(TransformOverrideVersionContext);
}

const TransformOverrideBumpContext = createContext<(() => void) | null>(null);

/** Driver-only: re-render override consumers (call while paused, after writes). */
export function useTransformOverridesBump(): (() => void) | null {
  return useContext(TransformOverrideBumpContext);
}
