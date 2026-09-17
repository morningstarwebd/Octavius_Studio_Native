// use-media-pacing.ts
//
// Option B — playback waits for media readiness (endorsed by the product owner).
//
// Evidence: renderMs is 1-3ms (React innocent) but media:lag grows 120ms ->
// 323ms around a seam during live playback. The composition render clock
// (Remotion) is outrunning the media pipeline. Driving the playhead faster
// than the media can decode just widens the divergence that shows up as a
// visually-wrong seam / stale-frame mismatch.
//
// This hook makes the preview clock follow media readiness instead of the
// other way around: when an incoming video clip has just become active at a
// boundary but its media element is not yet paint-ready, it briefly pauses the
// live Remotion Player (freezing the outgoing held frame) until the incoming
// media reaches readyState >= 3 and is not seeking, then resumes. A short
// deliberate hold is far better than a 300ms divergence.
//
// Safety:
//  - Only acts at boundaries (video clips active within the last GRACE_MS).
//  - Grace + hysteresis so a healthy mount (preload-warmed) never triggers it.
//  - Ignores the cached overlay path (pre-rendered media is already smooth).
//  - Resumes only when the engine still says isPlaying (won't fight the user
//    pressing pause).
//
// This is behavior, not telemetry — the existing FRAME SKIP store/media
// bridges are left untouched, and only rare "PACING HOLD/RESUME" events log.

import { useEffect, useRef } from "react";
import { engineStore } from "../engine/engine-core";
import { probeClipSourceDom, canPaintFrame } from "./get-clip-source";
import { handoffTelemetry, startupTelemetry, markStartupHold, logStartupSummary, cutReleaseTelemetry, resetCutReleaseTelemetry } from "./handoff-telemetry";
import { isIncomingPreloadReady, getIncomingPreload } from "./incoming-preload";
import { mergedInternalBoundaryIds } from "./merge-boundaries";
import { dbg } from "../utils/debug-logger";

type PacingPlayerRef = { current: { play(): void; pause(): void } | null };

const SAMPLE_MS = 80;
const GRACE_MS = 450; // detect up to 450ms AFTER the seam (post-seam fallback)
const PRE_SEAM_MS = 120; // detect up to 120ms BEFORE the seam (freeze on outgoing)
const MAX_HOLD_MS = 1000; // dead-source protection: healthy clips paint in ~33-100ms, so this is an exceptional path, never a normal release.
const PLAY_START_MAX_WAIT_MS = 250; // active-clip gate: max wait for the pipeline at Play-start

// Paintability gate for the seam hold. Delegates to canPaintFrame() so the hold
// requires the REAL mounted element to be able to actually paint a frame
// (readyState>=2 AND videoWidth>0 AND videoHeight>0 AND valid currentTime AND
// not seeking) — not merely the weaker "readyState>=2 && !seeking" it used to
// check, and never the off-DOM proxy. The proxy-ready signal is only consumed at
// pre-seam (to permit the cross) and as an ABSENT-element fallback (replay
// phantom) in sample(). See canPaintFrame() in get-clip-source.ts.
const isIncomingRealReady = (clipId: string): boolean => canPaintFrame(clipId);

export function useMediaPacing(
  livePlayerRef: PacingPlayerRef,
  isPlaying: boolean,
  cachedActive: boolean,
): void {
  const heldRef = useRef(false);
  const heldClipIdRef = useRef<string | null>(null);
  const holdStartRef = useRef(0);
  // Per-cut guard so [Cut:SEAM-CANDIDATE] logs once per boundary.
  const cutCandidateLoggedRef = useRef<string | null>(null);
  // Replay guard (Fix B hardening): once a cut is released via the warmed
  // preload proxy (because the live <video> never mounted on replay), never
  // re-engage the hold for that clip again this playback pass. This makes the
  // ~2.7s failOpen oscillation structurally impossible even if the real
  // element stays absent for the whole pass.
  const proxyFallbackDoneRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    if (cachedActive || !isPlaying) {
      heldRef.current = false;
      heldClipIdRef.current = null;
      return;
    }
    // Fresh playback pass: forget any prior proxy-fallback releases so the
    // guard is active again (Fix B hardening).
    proxyFallbackDoneRef.current.clear();

    // Release the seam hold. Deterministic: only when the incoming clip's
    // warm-up is media-ready (preload readyState>=2) OR the bounded hold times
    // out (fail-open). Never a fixed "wait N ms then hope" delay.
      const releaseHold = (clipId: string | null, holdDurationMs: number) => {
        heldRef.current = false;
        heldClipIdRef.current = null;
        const failOpen = holdDurationMs > MAX_HOLD_MS;
        if (failOpen && clipId) {
          console.warn("[PAINTABILITY TIMEOUT]", {
            clipId,
            holdDurationMs,
            note: "dead-source protection: real element never became paintable",
          });
        }
        // Classify how the hold released, for telemetry: on replay the live
        // <video> can be absent from the DOM while the off-DOM preload proxy is
        // warmed — that fallback release is the fix for the ~2.7s failOpen stall.
        const realOK = !failOpen && clipId ? isIncomingRealReady(clipId) : false;
        const rp = clipId ? probeClipSourceDom(clipId, "video") : null;
        const proxyFallback =
          !failOpen &&
          !realOK &&
          rp?.elementExists === false &&
          clipId
            ? isIncomingPreloadReady(clipId)
            : false;
        const releaseVia = failOpen
          ? "failOpen"
          : realOK
            ? "realReady"
            : proxyFallback
              ? "proxyFallback"
              : "proxyReady";
        handoffTelemetry.cutMediaPacing = {
          holding: false,
          releasedFailOpen: failOpen,
          holdElapsedMs: holdDurationMs,
        };
        if (isPlaying) {
          try { livePlayerRef.current?.play(); } catch { /* ignore */ }
        }
        dbg("player", "PACING RESUME — media ready", {
          clipId,
          failOpen,
          holdDurationMs: holdDurationMs.toFixed(0),
        });
        console.warn("[Cut:SEAM-HOLD]", {
          clipId,
          holdStartedAt: holdStartRef.current,
          holdDurationMs,
          releaseReason: failOpen ? "failOpen" : "ready",
          releaseVia,
          realElementExists: rp?.elementExists ?? null,
          realReadyState: rp?.readyState ?? null,
          realVideoWidth: rp?.videoWidth ?? null,
          realVideoHeight: rp?.videoHeight ?? null,
          preloadReadyState: clipId
            ? getIncomingPreload(clipId)?.el.readyState ?? null
            : null,
        });
        // Cut handoff release timing: record when the seam hold released the
        // playhead, and (for the "ready" path) when the incoming became ready.
        cutReleaseTelemetry.holdReleasedAt = performance.now();
        if (!failOpen && cutReleaseTelemetry.incomingReadyAt == null) {
          cutReleaseTelemetry.incomingReadyAt = performance.now();
        }
        if (failOpen && startupTelemetry.firstFailOpenAt == null) {
          startupTelemetry.firstFailOpenAt = performance.now();
          logStartupSummary();
        }
        // Fix B: once a cut's hold is released, never re-engage it again this
        // playback pass. This makes the failOpen oscillation (replay cold-mount
        // stall) structurally impossible — a cut holds at most once.
        if (clipId) proxyFallbackDoneRef.current.add(clipId);
        // Fix B diagnostic: a failOpen or proxyFallback release means the live
        // <video> was not yet paint-ready at the cut. Report whether it was
        // ABSENT from the DOM (remount bug) or PRESENT-but-cold (seeking /
        // readyState<2) so the next run shows which root cause fired.
        if ((releaseVia === "failOpen" || releaseVia === "proxyFallback") && clipId) {
          const rendered = Array.from(
            document.querySelectorAll<HTMLElement>("[data-clip-id]"),
          ).map((el) => el.getAttribute("data-clip-id") ?? "");
          const inDom = rendered.includes(clipId);
          const videoElPresent = !!document.querySelector(
            `.video-${clipId} video`,
          );
          dbg("player", "NON-READY RELEASE at cut — live <video> not paint-ready", {
            clipId,
            releaseVia,
            realAbsentFromDom: !inDom || !videoElPresent,
            inCompositionDom: inDom,
            videoElPresent,
            realReadyState: rp?.readyState ?? null,
            realSeeking: rp?.seeking ?? null,
          });
        }
      };

    const sample = () => {
      const st = engineStore.getState();
      const playheadMs = st.ui?.playheadTime ?? 0;

      // Find an incoming video clip at/near the seam. Detect BOTH pre-seam
      // (still on the outgoing's last frame) and post-seam (just entered the
      // incoming) so we can freeze the playhead on the outgoing frame BEFORE
      // crossing into an unready incoming clip.
      // ── Seam-candidate detection + [Cut:SEAM-CANDIDATE] diagnostics ──
      // A seam is a handoff from an OUTGOING clip to this INCOMING one, so it
      // must have an adjacent predecessor clip ending ~where it begins. This
      // structurally excludes the timeline start (display.from = 0, no
      // predecessor), leading/lone clips, and isolated clips — a hold there
      // has no outgoing frame to freeze on and is a false trigger (the
      // startup hitch). A genuine cut (A.to ≈ B.from) still qualifies.
      let boundaryClipId: string | null = null;
      let nearBoundaryClipId: string | null = null;
      let predInfo: { id: string; distance: number } | null = null;
      for (const id of Object.keys(st.clips)) {
        const c = st.clips[id];
        if (c.type !== "video") continue;
        const from = c.display?.from ?? 0;
        const preSeam = from - playheadMs;
        const postSeam = playheadMs - from;
        if (
          !(
            (preSeam >= 0 && preSeam <= PRE_SEAM_MS) ||
            (postSeam >= 0 && postSeam <= GRACE_MS)
          )
        ) {
          continue;
        }
        // Find the adjacent outgoing predecessor (smallest gap).
        let best: { id: string; distance: number } | null = null;
        for (const oid of Object.keys(st.clips)) {
          if (oid === id) continue;
          const o = st.clips[oid];
          if (o.type !== "video") continue;
          const to = o.display?.to ?? 0;
          const d = Math.abs(to - from);
          if (d <= PRE_SEAM_MS && (best == null || d < best.distance)) {
            best = { id: oid, distance: d };
          }
        }
        // First clip within the detection window is the logging target.
        if (nearBoundaryClipId == null) {
          nearBoundaryClipId = id;
          predInfo = best;
        }
        // Only clips WITH a predecessor qualify as a seam for the hold. Skip the
        // second half of a same-source merge: the renderer collapsed A+B into one
        // continuous segment, so there is no real media seam there (engaging a
        // hold would probe a non-existent `.video-${id}` and stall on replay).
        if (
          best != null &&
          boundaryClipId == null &&
          !mergedInternalBoundaryIds.has(id)
        ) {
          boundaryClipId = id;
        }
      }

      // Emit [Cut:SEAM-CANDIDATE] once per cut. The open question after the
      // black-frame trace: did the preload PROXY report ready while the real
      // Remotion <video> was still at readyState=0? If so, the gate concluded
      // "incoming ready, don't hold" and the playhead entered an unrenderable
      // element. Capturing both proxy and real state side-by-side proves it.
      if (nearBoundaryClipId) {
        if (cutCandidateLoggedRef.current !== nearBoundaryClipId) {
          cutCandidateLoggedRef.current = nearBoundaryClipId;
          const cand = st.clips[nearBoundaryClipId];
          const from = cand?.display?.from ?? 0;
          const preload = getIncomingPreload(nearBoundaryClipId);
          const realProbe = probeClipSourceDom(nearBoundaryClipId, "video");
          const hasPredecessor = predInfo != null;
          const incomingReadyProxy = isIncomingPreloadReady(nearBoundaryClipId);
          let engageReason: string;
          let skipReason: string | null = null;
          if (!hasPredecessor) { skipReason = "noPredecessor"; engageReason = "skipped"; }
          else if (incomingReadyProxy) { skipReason = "preloadProxyReady"; engageReason = "skipped"; }
          else if (heldRef.current) engageReason = "alreadyHolding";
          else engageReason = "engagedOrWouldEngage";
          console.warn("[Cut:SEAM-CANDIDATE]", {
            cutClipId: nearBoundaryClipId,
            wasSeamCandidate: hasPredecessor,
            predecessorClipId: predInfo?.id ?? null,
            predecessorDistanceMs: predInfo?.distance ?? null,
            preloadExists: preload != null,
            preloadReadyState: preload?.el.readyState ?? null,
            realElementExists: realProbe.elementExists,
            realReadyState: realProbe.readyState ?? null,
            realSeeking: realProbe.seeking ?? null,
            realVideoWidth: realProbe.videoWidth ?? null,
            realVideoHeight: realProbe.videoHeight ?? null,
            incomingReadyProxy,
            mergedInternalBoundary: mergedInternalBoundaryIds.has(nearBoundaryClipId),
            engageReason,
            skipReason,
            playheadMs,
            from,
          });
        }
      } else {
        cutCandidateLoggedRef.current = null;
      }

      // While holding at the seam (playhead frozen) keep holding even if the
      // detection window slips — release only on real readiness or fail-open.
      if (heldRef.current && !boundaryClipId) {
        const heldReady = heldClipIdRef.current
          ? (() => {
              const id = heldClipIdRef.current!;
              const p = probeClipSourceDom(id, "video");
              // Fall back to the warmed proxy if the real element is absent
              // (replay case) so the hold can't stall forever on a phantom.
              return (
                isIncomingRealReady(id) ||
                (!p.elementExists && isIncomingPreloadReady(id))
              );
            })()
          : false;
        if (
          heldReady ||
          performance.now() - holdStartRef.current > MAX_HOLD_MS
        ) {
          releaseHold(heldClipIdRef.current, performance.now() - holdStartRef.current);
        } else {
          handoffTelemetry.cutMediaPacing.holding = true;
          handoffTelemetry.cutMediaPacing.holdElapsedMs =
            performance.now() - holdStartRef.current;
        }
        return;
      }

      if (!boundaryClipId) {
        if (heldRef.current) {
          heldRef.current = false;
          heldClipIdRef.current = null;
          handoffTelemetry.cutMediaPacing = {
            holding: false,
            releasedFailOpen: false,
            holdElapsedMs: 0,
          };
          try { livePlayerRef.current?.play(); } catch { /* ignore */ }
        }
        return;
      }

      // Release/hold gate split across the seam:
      //  - PRE-SEAM:  the real <video> isn't mounted yet, so we can't read its
      //               readiness. We permit the cross once the off-DOM preload
      //               proxy's media is loaded — that is what lets the real
      //               element mount and decode once the playhead crosses.
      //  - POST-SEAM: the real element is now mounted; hold (keep the outgoing
      //               frame visible via the boundary-hold clamp) until IT
      //               reaches readyState>=2 && !seeking. This is the actual fix
      //               for the black frame: the proxy was ready while the real
      //               element was still at readyState=0.
      const cutFrom = st.clips[boundaryClipId]?.display?.from ?? 0;
      const isPostSeam = playheadMs >= cutFrom;
      const proxyReady = isIncomingPreloadReady(boundaryClipId);
      const realReady = isIncomingRealReady(boundaryClipId);
      const realAbsent = !probeClipSourceDom(boundaryClipId, "video").elementExists;
      // On replay the live <video> for the incoming clip COLD-MOUNTS at the cut
      // (it's present in the DOM but seeking / readyState<2) and takes >750ms
      // to reach readyState>=2, while the off-DOM preload proxy is already warm
      // (preloadReadyState:4). The real-only gate then times out, but the real
      // element is still warming → it re-holds → failOpen oscillation (~750ms ×
      // N ≈ 2.7s stall at the cut). So at post-seam we also accept the warmed
      // proxy as a release signal: the real element is mounted (Post-seam, not
      // Pre-seam) and will catch up within a frame or two of resuming playback.
      // True when it's safe to reveal/advance into the incoming.
      // Post-seam: release only when the REAL incoming element can actually paint
      // a frame (canPaintFrame, via realReady). The off-DOM proxy being ready no
      // longer releases the cut — that was the decode-readiness race
      // (realElementExists:true, readyState:0, videoWidth:0 at the cut). The proxy
      // is accepted ONLY as a fallback when the real element is genuinely ABSENT
      // (the replay phantom), never when it is merely cold.
      const incomingRelease = isPostSeam
        ? (realReady || (realAbsent && proxyReady))
        : proxyReady;
      // True while the incoming cannot yet be shown seamlessly.
      const incomingHold = !incomingRelease;

      if (heldRef.current) {
        handoffTelemetry.cutMediaPacing.holding = true;
        handoffTelemetry.cutMediaPacing.holdElapsedMs =
          performance.now() - holdStartRef.current;
      }

      if (
        !heldRef.current &&
        incomingHold &&
        // Fix B hardening: never re-engage for a clip we already released via
        // the proxy fallback this pass (live <video> never mounted on replay).
        !proxyFallbackDoneRef.current.has(boundaryClipId)
      ) {
        // Engage proactively at the seam while still on the outgoing frame.
        heldRef.current = true;
        heldClipIdRef.current = boundaryClipId;
        holdStartRef.current = performance.now();
        handoffTelemetry.cutMediaPacing = {
          holding: true,
          releasedFailOpen: false,
          holdElapsedMs: 0,
        };
        try { livePlayerRef.current?.pause(); } catch { /* ignore */ }
        dbg("player", "PACING HOLD — incoming media not ready (seam)", {
          clipId: boundaryClipId,
          preloadReadyState:
            getIncomingPreload(boundaryClipId)?.el.readyState ?? null,
          preSeamMs: (st.clips[boundaryClipId]?.display?.from ?? 0) - playheadMs,
        });
        console.warn("[Cut:SEAM-HOLD]", {
          clipId: boundaryClipId,
          holdStartedAt: holdStartRef.current,
          holdDurationMs: 0,
          releaseReason: "engaged",
          isPostSeam,
          preloadReadyState:
            getIncomingPreload(boundaryClipId)?.el.readyState ?? null,
          realReadyState:
            probeClipSourceDom(boundaryClipId, "video").readyState ?? null,
          realVideoWidth:
            probeClipSourceDom(boundaryClipId, "video").videoWidth ?? null,
          realVideoHeight:
            probeClipSourceDom(boundaryClipId, "video").videoHeight ?? null,
        });
        // Startup telemetry: record the first seam hold (and whether it is the
        // false timeline-start trigger).
        resetCutReleaseTelemetry();
        if (startupTelemetry.firstSeamHoldAt == null) {
          startupTelemetry.firstSeamHoldAt = holdStartRef.current;
          startupTelemetry.firstSeamHoldClipId = boundaryClipId;
          startupTelemetry.firstSeamHoldFrom =
            st.clips[boundaryClipId]?.display?.from ?? 0;
          startupTelemetry.firstSeamHoldPreloadReady =
            getIncomingPreload(boundaryClipId)?.el.readyState ?? null;
          startupTelemetry.seamHoldAtFrom0 = startupTelemetry.firstSeamHoldFrom === 0;
        }
        // Only attribute a hold to STARTUP if it happens within the first
        // second of playback; the real cut at ~1.7s is a separate event and is
        // captured by [Cut:SEAM-HOLD] instead.
        if (
          startupTelemetry.playPressedAt != null &&
          performance.now() - startupTelemetry.playPressedAt < 1000
        ) {
          markStartupHold("seamHold");
        }
      } else if (
        heldRef.current &&
        (incomingRelease ||
          performance.now() - holdStartRef.current > MAX_HOLD_MS)
      ) {
        releaseHold(boundaryClipId, performance.now() - holdStartRef.current);
      }
    };

    // Play-start gate (media lifecycle fix #3): sample IMMEDIATELY when playback
    // starts, not after the first interval tick, so a freshly-created post-edit
    // clip is gated before any visible divergence. MAX_HOLD_MS bounds the hold.
    sample();
    const iv = setInterval(sample, SAMPLE_MS);

    // Active-clip play-start gate (media lifecycle fix #5): the boundary gate
    // above only fires when the playhead is within GRACE_MS of a cut. But right
    // after a split/trim the clip CONTAINING the playhead holds a fresh id too
    // (both halves are remounted), so if the user presses Play mid-clip there's
    // no boundary nearby and the fresh pipeline cold-mounts un-gated. So at play
    // start we ALSO wait — briefly, bounded, fail-open — on the active clip's
    // media before letting playback chase it. A 50-250ms hidden preparation
    // delay feels instant; a visible A/V mismatch does not.
    const st0 = engineStore.getState();
    const ph0 = st0.ui?.playheadTime ?? 0;
    let activeClipId: string | null = null;
    for (const id of Object.keys(st0.clips)) {
      const c = st0.clips[id];
      if (c.type !== "video") continue;
      const from = c.display?.from ?? 0;
      const to = c.display?.to ?? from;
      if (ph0 >= from && ph0 < to) { activeClipId = id; break; }
    }
    if (activeClipId) {
      const ready = (id: string) => {
        const p = probeClipSourceDom(id, "video");
        return p.elementKind === "video" && p.readyState != null && p.readyState >= 3 && p.seeking === false;
      };
      if (!ready(activeClipId)) {
        try { livePlayerRef.current?.pause(); } catch { /* ignore */ }
        dbg("player", "PLAY GATE — waiting for active clip media (pipeline warm-up)", {
          clipId: activeClipId,
        });
        if (
          startupTelemetry.playPressedAt != null &&
          performance.now() - startupTelemetry.playPressedAt < 1000
        ) {
          markStartupHold("playStartGate");
        }
        const start = performance.now();
        let cancelled = false;
        const gateIv = setInterval(() => {
          if (cancelled) return;
          if (ready(activeClipId) || performance.now() - start > PLAY_START_MAX_WAIT_MS) {
            clearInterval(gateIv);
            if (isPlaying) {
              try { livePlayerRef.current?.play(); } catch { /* ignore */ }
            }
            dbg("player", "PLAY GATE RESUME — active clip media ready", { clipId: activeClipId });
          }
        }, 40);
        return () => {
          cancelled = true;
          clearInterval(gateIv);
          clearInterval(iv);
        };
      }
    }

    return () => clearInterval(iv);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isPlaying, cachedActive]);
}
