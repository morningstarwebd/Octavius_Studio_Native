"use client";

import React, { createContext, useCallback, useContext, useRef, useState } from "react";
import type { KeyValue } from "../engine/keyframe-engine";
import { setEffectParamValue } from "../engine/property-registry";

/** effectId → param → evaluated value */
export type EffectRuntimeParams = Record<string, Record<string, KeyValue>>;
/** clipId → effect runtime params */
export type EffectParamOverridesMap = Map<string, EffectRuntimeParams>;

type EffectParamOverridesRef = React.MutableRefObject<EffectParamOverridesMap>;

const EffectParamOverrideContext = createContext<EffectParamOverridesRef | null>(null);
const EffectParamOverrideVersionContext = createContext(0);
const EffectParamOverrideBumpContext = createContext<(() => void) | null>(null);

/**
 * Provides a ref-based map of keyframe-evaluated effect parameters per frame.
 *
 * During playback, useKeyframePlayback samples every "effect.{id}.{param}"
 * track and writes evaluated values here. Player items (video/image) read
 * this map during their per-frame render and merge the values over each
 * applied effect's static params BEFORE building CSS filters / GPU uniforms.
 *
 * The keyframe engine never touches WebGL uniforms directly (spec Phase 15) —
 * it only overrides the parameter object handed to the existing renderers,
 * so effect execution order and shader paths are untouched.
 *
 * A companion VERSION context is bumped by the driver ONLY while paused
 * (scrub / keyframe edits); items subscribing to it repaint instantly.
 */
export function EffectParamOverrideProvider({ children }: { children: React.ReactNode }) {
  const ref = useRef<EffectParamOverridesMap>(new Map());
  const [version, setVersion] = useState(0);
  const bump = useCallback(() => setVersion((v) => v + 1), []);
  return (
    <EffectParamOverrideContext.Provider value={ref}>
      <EffectParamOverrideVersionContext.Provider value={version}>
        <EffectParamOverrideBumpContext.Provider value={bump}>
          {children}
        </EffectParamOverrideBumpContext.Provider>
      </EffectParamOverrideVersionContext.Provider>
    </EffectParamOverrideContext.Provider>
  );
}

/**
 * Returns the mutable ref map for effect parameter overrides.
 * Returns null outside a provider (SSR/tests) — callers must no-op.
 */
export function useEffectParamOverrides(): EffectParamOverridesRef | null {
  return useContext(EffectParamOverrideContext);
}

/**
 * Re-render subscription: changes when the driver bumps override data while
 * paused. Combine with useEffectParamOverrides() in components that render
 * from the override map.
 */
export function useEffectParamOverridesVersion(): number {
  return useContext(EffectParamOverrideVersionContext);
}

/** Driver-only: re-render override consumers (call while paused, after writes). */
export function useEffectParamOverridesBump(): (() => void) | null {
  return useContext(EffectParamOverrideBumpContext);
}

/**
 * Merge helper used by player items: returns the params for one effect with
 * any evaluated overrides layered over the static params.
 *
 * A parameter path may be DOTTED (`basicCorrection.whiteBalance.temperature`)
 * because the effect's params bag is a nested object. A shallow spread would
 * let the nested object WIN over the dotted override key — the animated value
 * would never reach the renderer. The overrides are therefore written through
 * the canonical dotted-path resolver, so the nested branch is replaced (not
 * shadowed) by the evaluated value.
 */
export function mergeEffectParams(
  overridesRef: EffectParamOverridesRef | null,
  clipId: string | undefined | null,
  effectId: string,
  staticParams: Record<string, unknown> | undefined
): Record<string, unknown> {
  const base = staticParams ?? {};
  if (!overridesRef || !clipId) return base;
  const override = overridesRef.current.get(clipId)?.[effectId];
  if (!override || Object.keys(override).length === 0) return base;
  let merged: Record<string, unknown> = base;
  for (const paramKey of Object.keys(override)) {
    merged = setEffectParamValue(merged, paramKey, override[paramKey]);
  }
  return merged;
}
