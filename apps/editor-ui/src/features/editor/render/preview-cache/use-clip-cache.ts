"use client";

/**
 * preview-cache/use-clip-cache.ts
 *
 * The V1 player-side hook. Given a clip, returns one of:
 *   - { mode: 'cache', url } if a fresh entry exists for the current
 *     effect+grading+rotoscope hash
 *   - { mode: 'live' }        if no entry, or the entry is stale
 *
 * Subscribes to the engine store and the cache status emitter so the
 * hook re-evaluates on every relevant mutation.
 */

import { useEffect, useState } from "react";
import { useEngineSelector } from "../../engine/engine-provider";
import { hashClip } from "./hash";
import { previewCache, subscribePreviewCacheStatus } from "./manager";
import type { ClipCacheEntry, PreviewCacheStatus } from "./types";

export type ClipCacheMode = "live" | "cache";

export interface ClipCacheResult {
  mode: ClipCacheMode;
  url: string | null;
  status: PreviewCacheStatus;
  entry: ClipCacheEntry | null;
}

export function useClipCache(clipId: string | null | undefined): ClipCacheResult {
  const clip = useEngineSelector((s) => (clipId ? s.clips[clipId] : null));
  const grading = useEngineSelector((s) => s.globalGrading);
  // Animated state for THIS clip. Without it the cache key ignored keyframes
  // and a stale bake kept winning over the animated result (fixed 2026-09-19).
  // Selected narrowly (this clip's tracks only) so an unrelated clip's keyframe
  // edit does not re-run this hook.
  const keyframeTracks = useEngineSelector((s) =>
    clipId ? s.keyframesByClip?.[clipId] : undefined,
  );
  const previewCacheId = useEngineSelector((s) => {
    if (!clipId) return null;
    const c = s.clips[clipId];
    return ((c?.details as Record<string, unknown> | undefined)?.previewCacheId as string | null) ?? null;
  });
  const [state, setState] = useState<ClipCacheResult>({
    mode: "live",
    url: null,
    status: "red",
    entry: null,
  });

  useEffect(() => {
    if (!clipId || !clip) {
      setState({ mode: "live", url: null, status: "red", entry: null });
      return;
    }
    const hashes = hashClip(clip, grading, clipId ? { [clipId]: keyframeTracks ?? {} } : undefined);
    const expected = hashes.effectHash + ":" + hashes.gradingHash + ":" + hashes.rotoscopeVersion;
    let cancelled = false;
    const evaluate = async () => {
      const result = await previewCache.getClipStatus(clipId, expected);
      if (cancelled) return;
      const liveId = previewCacheId;
      if (!liveId && result.status === "green") {
        setState({ mode: "live", url: null, status: "red", entry: null });
        return;
      }
      if (result.status === "green" && result.url && result.entry) {
        const clipEntry: ClipCacheEntry = result.entry as ClipCacheEntry;
        setState({ mode: "cache", url: result.url, status: "green", entry: clipEntry });
        return;
      }
      const liveEntry: ClipCacheEntry | null = (result.entry && result.entry.kind === "clip") ? (result.entry as ClipCacheEntry) : null;
      setState({ mode: "live", url: null, status: result.status, entry: liveEntry });
    };
    void evaluate();
    return () => {
      cancelled = true;
    };
  }, [clipId, clip, grading, previewCacheId, keyframeTracks]);

  useEffect(() => {
    return subscribePreviewCacheStatus(() => {
      // No-op: the state subscription above is the source of truth.
    });
  }, []);

  return state;
}
