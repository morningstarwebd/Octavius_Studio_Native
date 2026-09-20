"use client";

/**
 * preview-cache/use-segment-cache.ts
 *
 * The V2 player-side hook. Given a time, returns the segment entry
 * that covers it (if any) along with its object URL and freshness.
 *
 * Hot path invariants (this is the per-frame hook during playback):
 *
 *   1. The playhead moving inside a known-valid segment is FREE.
 *      No IDB reads, no hash recomputation, no object-URL fetches.
 *
 *   2. Re-evaluating the segment list only happens when:
 *        a. the playhead crosses a segment boundary, OR
 *        b. the cache mutates (entry written / invalidated), OR
 *        c. the root sequence / canvas / fps change.
 *
 *   3. Re-computing the composition hash + object URL only happens when:
 *        a. the picked candidate changes, OR
 *        b. the engine state mutates in a way that affects pixel output
 *           (clips, transitions, tracks, global grading, canvas, fps).
 *
 * Earlier implementation: subscribed to `clips`, `transitions`, `tracks`,
 * tweak, every effect add would re-evaluate. This version hashes each
 * slice and only re-evaluates when the hash string changes.
 */
import { useEffect, useMemo, useRef, useState, useCallback } from "react";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectAllClips, selectCanvasSize, selectFps } from "../../engine/selectors";
import { hashSegment } from "./hash";
import { previewCache, subscribePreviewCacheStatus } from "./manager";
import type { PreviewCacheStatus, SegmentCacheEntry } from "./types";
import { engineStore } from "../../engine/engine-core";
import { useIsBaking, useBakePlayheadIsolated } from "./bake-playhead-context";
import { dbg } from "../../utils/debug-logger";
import { enqueueSegmentBake } from "./segment-bake-host";
import {
  createClipFilter,
  filterActiveClipsWithState,
} from "../../player/filter-active-clips";
import { getVisibleNativePreviewImage } from "../../player/native-preview";
import {
  setBoundaryState,
  getBoundaryState,
  isNextSegmentReady,
} from "./playback-coordinator";
import { diagnostics } from "../diagnostics";

export interface SegmentCacheResult {
  status: PreviewCacheStatus;
  entry: SegmentCacheEntry | null;
  url: string | null;
}

const EMPTY_RESULT: SegmentCacheResult = {
  status: "red",
  entry: null,
  url: null,
};

function coversTime(entry: SegmentCacheEntry | null, timeMs: number): boolean {
  if (!entry) return false;
  return timeMs >= entry.startMs && timeMs < entry.endMs;
}

function pickCandidate(
  candidates: SegmentCacheEntry[],
  timeMs: number,
): SegmentCacheEntry | null {
  const covering = candidates.filter(
    (e) => e.status === "fresh" && timeMs >= e.startMs && timeMs < e.endMs,
  );
  if (covering.length === 0) return null;
  covering.sort((a, b) => a.endMs - a.startMs - (b.endMs - b.startMs));
  return covering[0];
}

function sameEntry(
  a: SegmentCacheEntry | null,
  b: SegmentCacheEntry | null,
): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return a.id === b.id && a.lastValidAt === b.lastValidAt;
}

function indexedById<T extends { id: string }>(items: T[]): Record<string, T> {
  const out: Record<string, T> = {};
  for (const it of items) out[it.id] = it;
  return out;
}

/**
 * Fast 32-bit FNV-1a hash of a string. We use string keys derived
 * from JSON.stringify of the slice. The string itself is only
 * allocated when the slice actually changes, so subsequent renders
 * compare two short strings instead of two trees.
 */
function hashString(s: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(36);
}

/**
 * Segment boundary readiness is now managed by the PlaybackCoordinator
 * in playback-coordinator.ts.  This hook writes to it via
 * setBoundaryState(); the cached playhead hook reads from it via
 * getBoundaryState().  Neither hook imports the other.
 */

export function useSegmentCache(): SegmentCacheResult {
  // CRITICAL perf fix: useSegmentCache used to take `timeMs` as a
  // prop and Player passed it from `useBakePlayhead()`, which
  // subscribed to ui.playheadTime via useEngineSelector.  That
  // caused Player to re-render 60 times per second during
  // playback.  We now read the playhead from a ref that is updated
  // by an imperative store subscription (no React state, no
  // re-render).  This eliminates the 60 Hz Player re-render that
  // was the main thread saturation source of the frame-by-frame
  // stutter.
  const isBaking = useIsBaking();
  const bakePlayheadMs = useBakePlayheadIsolated();
  // Ref that always holds the latest playhead time.  Updated
  // imperatively by a store subscription; never causes a React
  // re-render.
  const timeMsRef = useRef<number>(
    isBaking ? bakePlayheadMs : (engineStore.getState().ui?.playheadTime ?? 0),
  );
  useEffect(() => {
    if (isBaking) {
      timeMsRef.current = bakePlayheadMs;
      return;
    }
    // Live editor: subscribe to the store and write the playhead
    // into the ref on every dispatch.  No React state involved.
    timeMsRef.current = engineStore.getState().ui?.playheadTime ?? 0;
    const unsub = engineStore.subscribe(() => {
      timeMsRef.current = engineStore.getState().ui?.playheadTime ?? 0;
    });
    return unsub;
  }, [isBaking, bakePlayheadMs]);

  // Slice subscriptions: stable references until the content
  // actually changes.  SET_PLAYHEAD during playback returns the
  // same slices (only ui.playheadTime changes), so the
  // shallowEqual bail-out prevents any 60 Hz re-render.
  const rootSequenceId = useEngineSelector((s) => s.rootSequenceId);
  const canvas = useEngineSelector(selectCanvasSize);
  const fps = useEngineSelector(selectFps);
  const clipsRef = useEngineSelector((s) => s.clips);
  const transitionsRef = useEngineSelector((s) => s.transitions);
  const tracksRef = useEngineSelector((s) => s.tracks);
  const gradingRef = useEngineSelector((s) => s.globalGrading);
  // We also need the actual values for hashSegment inside the
  // validation effect. Subscribe to them with the *minimal*
  // selector that returns a stable reference (these are
  // project-level objects and they only change when their content
  // changes).
  const clips = useEngineSelector(selectAllClips);
  const grading = gradingRef;
  const transitions = transitionsRef;
  const tracks = tracksRef;
  // Hashes computed lazily, once per real edit.  useMemo on the
  // slice reference means these run AT MOST once per slice
  // mutation instead of 60 times per second.
  const clipsHash = useMemo(
    () => (clipsRef ? hashString(JSON.stringify(clipsRef)) : "0"),
    [clipsRef],
  );
  const transitionsHash = useMemo(
    () => (transitionsRef ? hashString(JSON.stringify(transitionsRef)) : "0"),
    [transitionsRef],
  );
  const tracksHash = useMemo(
    () => (tracksRef ? hashString(JSON.stringify(tracksRef)) : "0"),
    [tracksRef],
  );
  const gradingHash = useMemo(
    () => (gradingRef ? hashString(JSON.stringify(gradingRef)) : "0"),
    [gradingRef],
  );

  // Reactive state: active clip IDs at the current playhead position.
  // Updated imperatively in the rAF boundary loop when the playhead
  // moves to a region with a different active clip set.  Used as a
  // dependency for the validation effect so it re-validates when the
  // playhead crosses into a region with different clips.
  const [activeClipIdsAtPlayhead, setActiveClipIdsAtPlayhead] = useState<string>("");
  const lastActiveClipIdsRef = useRef<string>("");

  const candidateRef = useRef<SegmentCacheEntry | null>(null);
  const [result, setResult] = useState<SegmentCacheResult>(EMPTY_RESULT);
  // Ref that always holds the latest result.  Used inside effects
  // that need to read the current status without being in the deps.
  const resultRef = useRef(result);
  resultRef.current = result;

  const [cacheTick, setCacheTick] = useState(0);
  useEffect(() => {
    return subscribePreviewCacheStatus(() => {
      setCacheTick((t) => t + 1);
    });
  }, []);
  // Effect 1: re-pick a candidate when we cross a segment boundary.
  // CRITICAL perf fix: timeMs is no longer in this effect's deps
  // (we read it from timeMsRef).  The effect only re-runs on
  // structural changes (rootSequenceId, canvas, fps, cacheTick,
  // recheckTick) and on boundary crossings (the rAF loop bumps
  // recheckTick ONCE per crossing).  During steady-state
  // playback inside a segment this effect does not re-run at
  // all - no closure allocation, no Promise creation, no
  // microtask scheduling - which keeps the main thread free for
  // the cached <video> decoder to run smoothly.
  //
  // CRITICAL correctness fix: when picking a new candidate, check
  // if it is fresh and set status to "green" directly.  This
  // eliminates the "red then green" gap that would cause the
  // Player to mount the LIVE Remotion Player for one microtask
  // (which is what caused the "message handler" violations).
  const lastCheckedTimeRef = useRef<number>(-1);
  const [recheckTick, setRecheckTick] = useState(0);
  const lastBumpedAtRef = useRef<number>(-Infinity);
  const prefetchedForEndRef = useRef<number>(-1);
  // CRITICAL: prevent multiple recheckTick bumps per boundary crossing.
  // Without this, the rAF loop fires setRecheckTick every frame once
  // the playhead passes held.endMs, causing multiple redundant repick
  // queries and visible stutter at segment boundaries.
  const repickPendingRef = useRef(false);
  // Persistent filter instance: the fresh-state wrapper reports every clip
  // as "added" on every call (empty previous set), which is the per-tick
  // ACTIVE CLIPS CHANGED spam. A stable instance only reports real changes.
  const clipFilterRef = useRef(createClipFilter());
  useEffect(() => {
    let raf = 0;
    let cancelled = false;
    const PREFETCH_AHEAD_MS = 5000;
    const CHECK_INTERVAL_MS = 100;
    const lastCheckRef = { current: -Infinity };
    const tick = () => {
      if (cancelled) return;
      // Native Preview owns the pixels: the covered TS segment/cached path
      // needs no boundary checks, active-clip scans or repicks. The loop
      // stays scheduled (no teardown churn) and resumes on Native OFF.
      if (getVisibleNativePreviewImage() !== null) {
        raf = requestAnimationFrame(tick);
        return;
      }
      // Throttle boundary checks to ~10Hz so the rAF loop does
      // not saturate the main thread with IDB queries.
      const now = performance.now();
      if (now - lastCheckRef.current < CHECK_INTERVAL_MS) {
        raf = requestAnimationFrame(tick);
        return;
      }
      lastCheckRef.current = now;
      const held = candidateRef.current;
      const t = timeMsRef.current;

      // Update activeClipIdsAtPlayhead when the playhead moves to a
      // region with a different active clip set.  This triggers
      // re-validation in the validation effect.
      try {
        const allClips = Object.values(engineStore.getState().clips);
        const transitionsArr = Object.values(engineStore.getState().transitions ?? {});
        const activeClips = filterActiveClipsWithState(
          allClips as any,
          transitionsArr as any,
          t,
          clipFilterRef.current,
        );
        const clipIds = activeClips.map((c) => c.id).sort().join(",");
        if (clipIds !== lastActiveClipIdsRef.current) {
          lastActiveClipIdsRef.current = clipIds;
          setActiveClipIdsAtPlayhead(clipIds);
        }
      } catch { /* ignore filter errors in rAF */ }

      // Bump recheckTick ONCE per boundary crossing so the
      // repick effect below re-evaluates.  In steady-state
      // playback inside a segment this branch is a no-op.
      if (held && t >= held.endMs && !repickPendingRef.current) {
        repickPendingRef.current = true;
        lastBumpedAtRef.current = t;
        dbg("cache", `SEGMENT BOUNDARY CROSSED — triggering repick`, {
          timeMs: t.toFixed(1),
          heldEndMs: held.endMs,
          heldId: held.id,
          overshootMs: (t - held.endMs).toFixed(1),
        });
        setRecheckTick((x) => (x + 1) & 0x7fffffff);
      } else if (!held && t !== lastBumpedAtRef.current) {
        lastBumpedAtRef.current = t;
        setRecheckTick((x) => (x + 1) & 0x7fffffff);
      }
      // Pre-fetch the next segment's object URL when within the
      // look-ahead window of the held end.  Only do the IDB
      // read once per segment (deduped by prefetchedForEndRef).
      if (held && held.endMs - t <= PREFETCH_AHEAD_MS &&
          held.endMs !== prefetchedForEndRef.current) {
        prefetchedForEndRef.current = held.endMs;
        const endMs = held.endMs;
        const rid = rootSequenceId;

        const doPrefetch = () => {
          if (cancelled) return;
          (async () => {
            try {
              const all = await previewCache.getEntriesForTimeRange(
                rid, endMs, endMs + 100,
              );
              if (cancelled) return;
              const next = pickCandidate(all, endMs + 1);
              if (next && next.id !== held.id) {
                const url = await previewCache.getObjectUrl(next.id);
                setBoundaryState({
                  nextSegmentReady: !!url,
                  nextSegmentId: next.id,
                  reason: url ? "prefetch-complete" : "prefetch-failed",
                });
              } else {
                setBoundaryState({
                  nextSegmentReady: false,
                  nextSegmentId: null,
                  reason: "prefetch-failed",
                });
                void enqueueSegmentBake({
                  startMs: endMs,
                  endMs: endMs + 30000,
                  priority: "visible",
                });
              }
            } catch { /* ignore */ }
          })();
        };

        // Use requestIdleCallback for non-urgent pre-fetch work
        // so the main thread stays responsive for rendering.
        if (typeof requestIdleCallback === "function") {
          requestIdleCallback(doPrefetch, { timeout: 200 });
        } else {
          setTimeout(doPrefetch, 50);
        }
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      cancelled = true;
      cancelAnimationFrame(raf);
    };
  }, [rootSequenceId]);
  useEffect(() => {
    const held = candidateRef.current;
    const t = timeMsRef.current;
    if (coversTime(held, t)) {
      lastCheckedTimeRef.current = t;
      return;
    }
    if (held && t < held.endMs) {
      lastCheckedTimeRef.current = t;
      return;
    }
    // ── Strong green guard ──────────────────────────────────────
    // If we are already green with a valid URL and the held
    // candidate still covers the playhead (or we are within 1
    // frame of its end), skip the repick entirely.  This
    // prevents background cache mutations (other segments
    // finishing their bake) from triggering a spurious repick
    // that would SwapCachedVideoSrc → v.load() → black frames.
    //
    // Additionally, validate semantic correctness: recompute the
    // compositionHash and compare against the stored value.  If
    // they differ, the cache is stale (e.g. a clip was edited)
    // and we must force a repick.
    const cur = resultRef.current;
    if (cur.status === "green" && cur.url && cur.entry &&
        t >= cur.entry.startMs && t < cur.entry.endMs + (1000 / 30)) {
      // Semantic validity check: recompute compositionHash
      const t0 = performance.now();
      const currentHash = hashSegment(
        {
          clips: indexedById(clips),
          transitions: transitions ?? {},
          tracks: tracks ?? {},
          globalGrading: grading,
        } as never,
        cur.entry.startMs,
        cur.entry.endMs,
        { width: cur.entry.width, height: cur.entry.height },
        cur.entry.fps,
      );
      const hashMs = performance.now() - t0;

      if (currentHash.compositionHash === cur.entry.compositionHash) {
        // Truly green — same content
        lastCheckedTimeRef.current = t;
        repickPendingRef.current = false;
        return;
      }

      // Semantically stale — log and force repick
      dbg("cache", `STRONG GREEN GUARD: composition changed, forcing repick`, {
        oldHash: cur.entry.compositionHash,
        newHash: currentHash.compositionHash,
        hashMs: hashMs.toFixed(2),
        entryId: cur.entry.id,
      });
      diagnostics.emit("cache-stale-detected", {
        entryId: cur.entry.id,
        oldHash: cur.entry.compositionHash,
        newHash: currentHash.compositionHash,
        hashMs,
      });
      // Fall through to repick — don't return early
    }
    if (lastCheckedTimeRef.current === t) {
      return;
    }
    lastCheckedTimeRef.current = t;
    let cancelled = false;
    (async () => {
      dbg("cache", `useSegmentCache: querying cache for time`, {
        timeMs: t.toFixed(1),
        rootSequenceId,
      });
      const all = await previewCache.getEntriesForTimeRange(
        rootSequenceId,
        t,
        t + 0.001,
      );
      if (cancelled) return;
      const next = pickCandidate(all, t);
      if (!next) {
        const prev = resultRef.current;
        if (prev.status === "green" && prev.url && prev.entry) {
          const pastBoundary = prev.entry ? (t - prev.entry.endMs) : Infinity;
          const { nextSegmentReady } = getBoundaryState();
          // 1-frame grace ONLY when next segment is ready
          if (pastBoundary < (1000 / 30) && nextSegmentReady) {
            dbg("cache", `KEEPING GREEN — 1 frame grace, next ready`, {
              pastBoundary: pastBoundary.toFixed(1),
            });
            repickPendingRef.current = false;
            return;
          }
        }
        // Fall to red — live path takes over
        dbg("cache", `useSegmentCache: NO CACHED SEGMENT — status=red`, {
          timeMs: t.toFixed(1),
          entriesFound: all.length,
        });
        candidateRef.current = null;
        repickPendingRef.current = false;
        setResult({ status: "red", entry: null, url: null });
        return;
      }
      if (sameEntry(next, candidateRef.current)) {
        repickPendingRef.current = false;
        return;
      }
      dbg("cache", `useSegmentCache: found candidate`, {
        entryId: next.id,
        startMs: next.startMs,
        endMs: next.endMs,
        status: next.status,
        timeMs: t.toFixed(1),
      });
      candidateRef.current = next;
      // If the entry is fresh, set green directly and pre-warm
      // the object URL so the <video> can start playing immediately.
      if (next.status === "fresh") {
        const url = await previewCache.getObjectUrl(next.id);
        if (cancelled) return;
        if (url) {
          dbg("cache", `useSegmentCache: FRESH → GREEN`, {
            entryId: next.id,
            url: url.substring(0, 60) + "...",
          });
          repickPendingRef.current = false;
          setResult({ status: "green", entry: next, url });
          diagnostics.emit("cache-status", { from: resultRef.current.status, to: "green", entryId: next.id, urlPresent: true });
          return;
        }
      }
      dbg("cache", `useSegmentCache: candidate NOT fresh → red`, {
        entryId: next.id,
        status: next.status,
      });
      repickPendingRef.current = false;
      setResult({ status: "red", entry: next, url: null });
      diagnostics.emit("cache-status", { from: resultRef.current.status, to: "red", entryId: next?.id ?? null, urlPresent: false });
    })();
    return () => { cancelled = true; };
  }, [rootSequenceId, canvas.width, canvas.height, fps, cacheTick, recheckTick]);

  // Effect 2: validate held candidate.
  const heldId = candidateRef.current?.id ?? null;
  useEffect(() => {
    const held = candidateRef.current;
    if (!held) {
      setResult(EMPTY_RESULT);
      return;
    }
    let cancelled = false;
    const validate = async () => {
      dbg("cache", `useSegmentCache: validating candidate`, {
        entryId: held.id,
        startMs: held.startMs,
        endMs: held.endMs,
      });
      const expected = hashSegment(
        {
          clips: indexedById(clips),
          transitions: transitions ?? {},
          tracks: tracks ?? {},
          globalGrading: grading,
        } as never,
        held.startMs,
        held.endMs,
        { width: held.width, height: held.height },
        held.fps,
      );
      if (cancelled) return;

      // Log hash transition: detect what changed between the stored
      // compositionHash and the freshly computed one.
      const oldHash = held.compositionHash;
      const newHash = expected.compositionHash;
      if (oldHash !== newHash) {
        dbg("cache", `useSegmentCache: HASH MISMATCH — cache stale`, {
          entryId: held.id,
          oldHash,
          newHash,
          entryStartMs: held.startMs,
          entryEndMs: held.endMs,
          oldClipIds: held.clipIds?.join(","),
          newClipIds: expected.clipIds?.join(","),
        });
        diagnostics.emit("cache-hash-mismatch", {
          entryId: held.id,
          oldHash,
          newHash,
          oldClipIds: held.clipIds,
          newClipIds: expected.clipIds,
        });
      }

      const url = await previewCache.getObjectUrl(held.id);
      if (cancelled) return;
      if (!url) {
        // If we are already green with a valid URL from a previous
        // validation, keep the old entry alive.  The cached video
        // is still a valid approximation and bouncing to red forces
        // the player to mount the slow live Remotion path, which
        // causes visible stutter.  Only set red if we were not
        // already green (i.e. this is the first validation).
        const currentResult = resultRef.current;
        if (currentResult.status === "green" && currentResult.url) {
          dbg("cache", `useSegmentCache: validation FAILED but keeping GREEN (stale URL still valid)`, {
            entryId: held.id,
            oldUrl: currentResult.url.substring(0, 60) + "...",
          });
          return; // keep current green result
        }
        dbg("cache", `useSegmentCache: validation FAILED — no URL`, { entryId: held.id });
        setResult({ status: "red", entry: held, url: null });
        return;
      }
      dbg("cache", "useSegmentCache: validation PASSED to GREEN", {
        entryId: held.id,
        url: url.substring(0, 60) + "...",
      });
      setResult({ status: "green", entry: held, url });
    };
    void validate();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [heldId, clipsHash, transitionsHash, tracksHash, gradingHash, canvas.width, canvas.height, fps, activeClipIdsAtPlayhead]);

  return result;
}
