"use client";

/**
 * useKeyframePlayback
 * ────────────────────
 * Runs on every animation frame during playback.
 * Reads keyframes from module-level store, samples values,
 * and writes transform patches into a ref-based override map.
 *
 * This does NOT dispatch to engineStore — the override map is read
 * directly by BaseSequence when building CSS styles. This avoids:
 *   - UPDATE_CLIP reducer creating new clip references
 *   - useEngineSelector(selectAllClips) triggering CompositionInner re-renders
 *   - Timeline / Ruler / Playhead re-renders
 *   - Preview-cache-middleware marking entries stale
 *
 * All state is read imperatively from engine store (no React subscriptions
 * inside the RAF loop) to avoid dependency cycles.
 */

import { useEffect, useRef } from "react";
import {
  getKeyframesDirect,
  getKeyframesVersion,
  sampleValueDirect,
  type AnimatableProperty,
} from "../store/use-keyframe-store";
import { engineStore } from "../engine/engine-core";
import { useTransformOverrides, useTransformOverridesBump } from "../player/transform-override-context";
import { useEffectParamOverrides, useEffectParamOverridesBump, type EffectRuntimeParams } from "../player/effect-param-override-context";
import { isEffectPropertyId, parseEffectPropertyId } from "../engine/property-registry";
import { sampleKeyValue } from "../engine/keyframe-engine";
import { ADJUSTMENT_DEFS, findOwnedAdjustment } from "../engine/adjustment-effects";
import type { Clip, Transform } from "../engine/engine-core";

// Module-scope cache. The engine keeps `state.clips` as a stable
// reference until any clip is added/updated/removed.  When that
// reference does not change we can return the previously computed
// array.  This turns Object.values(state.clips) from an N-clone
// allocation per RAF tick into a single identity check.
let allClipsCache: Clip[] | null = null;
let lastClipsRef: Record<string, Clip> | null = null;

function getAllClipsCached(clips: Record<string, Clip> | undefined): Clip[] {
  if (!clips) return [];
  if (clips === lastClipsRef && allClipsCache) return allClipsCache;
  lastClipsRef = clips;
  allClipsCache = Object.values(clips) as Clip[];
  return allClipsCache;
}

/**
 * Convert a keyframe store value (UI units) to the engine transform field.
 */
function applyTransformPatch(
  prop: AnimatableProperty,
  value: number
): Partial<Transform> | null {
  switch (prop) {
    case "positionX":
      return { x: value };
    case "positionY":
      return { y: value };
    case "rotation":
      return { rotate: value };
    case "opacity":
      return { opacity: Math.min(1, Math.max(0, value / 100)) };
    case "scale":
      return { scaleX: value / 100, scaleY: value / 100 };
    case "scaleX":
      return { scaleX: value / 100 };
    case "scaleY":
      return { scaleY: value / 100 };
    case "anchorX":
      return { anchorX: Math.min(1, Math.max(0, value / 100)) };
    case "anchorY":
      return { anchorY: Math.min(1, Math.max(0, value / 100)) };
    default:
      return null;
  }
}

export function useKeyframePlayback() {
  const rafRef = useRef<number | null>(null);
  // Dirty-check inputs: effective sample time + keyframe-data version.
  const lastTimeRef = useRef<number>(-1);
  const lastKfVerRef = useRef<number>(-1);
  const overridesRef = useTransformOverrides();
  const effectOverridesRef = useEffectParamOverrides();
  const transformBump = useTransformOverridesBump();
  const effectBump = useEffectParamOverridesBump();

  useEffect(() => {
    if (!overridesRef && !effectOverridesRef) return;

    const tick = () => {
      rafRef.current = requestAnimationFrame(tick);

      const state = engineStore.getState();
      const ui = state.ui as { playheadTime?: number; isPlaying?: boolean } | undefined;
      const playing = !!ui?.isPlaying;
      const kfVersion = getKeyframesVersion();

      // ── Time source (fixes preview lag + scrub jitter) ─────────────────
      // PAUSED: use the LOGICAL playhead (ui.playheadTime). It updates
      // synchronously on every scrub/edit, so keyframe edits show their
      // effect in the very next frame and dragging never lags behind an
      // async video seek (no more back-and-forth).
      // PLAYING: use the player's actual frame — ui.playheadTime is
      // throttled to ~7Hz during playback and would stutter.
      let timelineMs: number;
      if (playing) {
        const player = state.playerRef as { getCurrentFrame?: () => number } | null;
        let currentFrame: number;
        try {
          currentFrame = player?.getCurrentFrame?.() ?? 0;
        } catch {
          return;
        }
        const rootSeq = state.sequences?.[state.rootSequenceId];
        const fps = rootSeq?.fps ?? 30;
        timelineMs = (currentFrame / fps) * 1000;
      } else {
        timelineMs = typeof ui?.playheadTime === "number" ? ui.playheadTime : 0;
      }

      // Resample when time moved OR keyframe data changed — this is what
      // makes paused edits appear immediately in the preview.
      if (timelineMs === lastTimeRef.current && kfVersion === lastKfVerRef.current) return;
      lastTimeRef.current = timelineMs;
      lastKfVerRef.current = kfVersion;

      const keyframesByClip = getKeyframesDirect();
      const kfClipIds = Object.keys(keyframesByClip);

      const allClips = getAllClipsCached(state.clips);

      // Index clips by id once per change (the cache above makes this
      // free). The previous implementation did llClips.find(c => c.id === clipId)
      // for every keyed clip every frame, which is O(M*K) per RAF tick.
      const clipsById = new Map<string, Clip>();
      for (const c of allClips) clipsById.set(c.id, c);

      // Collect all transform patches per clip
      const clipPatches: Record<string, Partial<Transform>> = {};
      // Evaluated effect runtime params per clip (spec Phase 14/15)
      let hasEffectOverrides = false;
      const effectParamsByClip: Record<string, EffectRuntimeParams> = {};

      for (const [clipId, clipKFs] of Object.entries(keyframesByClip)) {
        if (!clipKFs) continue;
        const clip = clipsById.get(clipId);
        if (!clip) continue;

        const clipStart = clip.display?.from ?? 0;
        const clipEnd = clip.display?.to ?? 0;

        if (timelineMs < clipStart || timelineMs > clipEnd) continue;

        const clipTimeMs = timelineMs - clipStart;
        let patch: Partial<Transform> = {};

        for (const [propKey, kfTrack] of Object.entries(clipKFs)) {
          if (!kfTrack || kfTrack.keyframes.length === 0) continue;

          // Effect-parameter tracks ("effect.{effectId}.{param}") feed the
          // effect renderer via the override map — never uniforms directly.
          if (isEffectPropertyId(propKey)) {
            const parsed = parseEffectPropertyId(propKey)!;
            const value = sampleKeyValue(kfTrack, clipTimeMs);
            const entry = (effectParamsByClip[clipId] ??= {});
            const paramsForEffect = (entry[parsed.effectId] ??= {});
            paramsForEffect[parsed.paramKey] = value;
            hasEffectOverrides = true;
            continue;
          }

          const prop = propKey as AnimatableProperty;
          const value = sampleValueDirect(clipId, prop, clipTimeMs);

          // Quick Adjustments (blur/brightness/contrast/saturation): when a
          // backing adjustment effect instance exists on the clip, feed the
          // evaluated value to it via the effect-override map so the GPU
          // pipeline animates too — not just the CSS fallback.
          if (prop in ADJUSTMENT_DEFS) {
            const def = ADJUSTMENT_DEFS[prop as keyof typeof ADJUSTMENT_DEFS];
            // Instance-keyed, never kind-keyed: a generic same-kind effect from
            // the Effects tab sits in the same stack and must not receive the
            // adjustment's animated value. The override is written under the
            // resolved instance's own id, so preview and native export animate
            // the same instance.
            const instance = findOwnedAdjustment(clip.appliedEffects, def.kind);
            if (instance) {
              const entry = (effectParamsByClip[clipId] ??= {});
              const paramsForEffect = (entry[instance.id] ??= {});
              paramsForEffect[def.paramKey] = value;
              hasEffectOverrides = true;
              continue;
            }
            // No instance → CSS fallback handles it at render time
            // (sampleRuntimeClipValues in player items). Nothing to do here.
            continue;
          }

          const transformPatch = applyTransformPatch(prop, value);
          if (transformPatch) {
            patch = { ...patch, ...transformPatch };
          }
        }

        if (Object.keys(patch).length > 0) {
          clipPatches[clipId] = patch;
        }
      }

      // Write effect overrides (ref write — no React re-render)
      if (effectOverridesRef) {
        if (hasEffectOverrides) {
          for (const [clipId, params] of Object.entries(effectParamsByClip)) {
            effectOverridesRef.current.set(clipId, params);
          }
        } else {
          effectOverridesRef.current.clear();
        }
      }

      if (!overridesRef) return;

      const clipIds = Object.keys(clipPatches);
      if (clipIds.length === 0) {
        // Clear overrides when no keyframes are active
        overridesRef.current.clear();
        return;
      }

      // Write directly to ref — no React re-render, no engine store mutation
      for (const clipId of clipIds) {
        overridesRef.current.set(clipId, clipPatches[clipId]);
      }

      // While PAUSED, items won't re-render on their own (Remotion only
      // renders on frame changes). Bump the override consumers so scrubbing
      // and keyframe edits show up in the preview immediately. During
      // playback we skip this — Remotion re-renders every frame anyway.
      if (!playing) {
        transformBump?.();
        effectBump?.();
      }

      // Lightweight diagnostics hook (harmless in prod; used by QA probes).
      const diagClipId = clipIds[0];
      (window as unknown as { __kfTick?: unknown }).__kfTick = {
        t: Date.now(),
        playing,
        timelineMs,
        kfVersion,
        clipsPatched: clipIds.length,
        effectClips: Object.keys(effectParamsByClip).length,
        diagClipId,
        diagPatch: diagClipId ? JSON.stringify(clipPatches[diagClipId]) : null,
      };
    };

    rafRef.current = requestAnimationFrame(tick);
    return () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      // Clear all overrides on cleanup
      overridesRef?.current.clear();
      effectOverridesRef?.current.clear();
    };
  }, [overridesRef, effectOverridesRef]);
}
