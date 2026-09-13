// media-playhead.ts
//
// Live-playback clock authority (Issue 2 — media-sync debt fix, Option 1).
//
// The live preview previously derived the engine playhead from Remotion's
// internal frame clock (getCurrentFrame()). That clock advances by wall-clock
// independent of whether the underlying <video> has actually decoded the
// frame, so after a cut (when the incoming <video> is still warming up) the
// timeline races ~1200ms ahead of the pixels — the sticky/freezy playback.
//
// This module makes the playhead follow the REAL decoded media instead,
// exactly like the cached-playback path (use-cached-playhead-advance.ts)
// already does. During auto-playback the playhead = active video's currentTime
// mapped back to the timeline; if the video can't keep up, the playhead simply
// stalls with it (playback waits for media) instead of outrunning decode.
//
// Authority matrix:
//   auto-playback + active video available (and not mid-seek) -> MEDIA
//   otherwise (scrub / seek / pause / no video element)          -> REMOTION
// Scrub/seek/pause are already excluded by the isPlaying guard in the caller;
// we additionally skip media-following while the probed element is `seeking`
// (its currentTime is mid-seek and stale) and fall back to the frame clock.

import { engineStore } from "../engine/engine-core";
import { computeOutputTimeFromSourceTime } from "../engine/keyframe-engine";
import { getKeyframesDirect } from "../store/use-keyframe-store";
import { probeClipSourceDom } from "./get-clip-source";

export function getLivePlayheadMs(): number | null {
  const st = engineStore.getState();
  const ph = st.ui?.playheadTime ?? 0;
  const clips = st.clips as Record<string, { display?: { from: number; to: number }; trim?: { from: number; to: number }; details?: Record<string, unknown>; type?: string }> | undefined;
  if (!clips) return null;

  // Select the active video clip containing the playhead. At a plain cut the
  // incoming clip (display.from <= ph < display.to) is the only one containing
  // ph; on overlap we prefer the clip that ends later (upper track). When no
  // video contains ph (gap / audio-only) we fall back to the frame clock.
  let chosenId: string | null = null;
  let chosenFrom = 0;
  for (const id of Object.keys(clips)) {
    const c = clips[id] as { display?: { from: number; to: number }; type?: string };
    if (c.type !== "video") continue;
    const from = c.display?.from ?? 0;
    const to = c.display?.to ?? from;
    if (ph >= from && ph < to) {
      if (chosenId == null) {
        chosenId = id;
        chosenFrom = from;
      } else if (to >= ((clips[chosenId] as { display?: { to: number } }).display?.to ?? chosenFrom)) {
        chosenId = id;
        chosenFrom = from;
      }
    }
  }
  if (!chosenId) return null;

  const probe = probeClipSourceDom(chosenId, "video");
  if (probe.elementKind !== "video" || !probe.elementExists) return null;
  // Mid-seek: currentTime is being moved and would be stale — use frame clock.
  if (probe.seeking === true) return null;
  const ct = probe.currentTime;
  if (typeof ct !== "number") return null;

  const chosenClip = clips[chosenId] as { display?: { from: number; to: number }; trim?: { from: number; to: number }; details?: Record<string, unknown> };
  const trimFrom = chosenClip.trim?.from ?? 0;
  const sourceMs = ct * 1000 - trimFrom;

  // ── Time-remap aware inverse ──────────────────────────────────────────
  // The video's currentTime is SOURCE time (trimFrom + integrated speed).
  // The naive `chosenFrom + sourceMs` assumes 1× and races/lags/dances under
  // time remapping. Invert through the clip's speed mapping instead.
  try {
    const kfByClip = getKeyframesDirect() as Record<string, Record<string, import("../engine/keyframe-engine").KeyframeTrack>>;
    const speedTrack =
      (kfByClip[chosenId]?.["timeRemap"] as import("../engine/keyframe-engine").KeyframeTrack | undefined) ??
      (kfByClip[chosenId]?.["playbackRate"] as import("../engine/keyframe-engine").KeyframeTrack | undefined);

    // Keyframed speed (ramp): invert the integrated speed curve.
    if (speedTrack && speedTrack.keyframes && speedTrack.keyframes.length > 0) {
      const displayFrom = chosenClip.display?.from ?? 0;
      const displayTo = chosenClip.display?.to ?? displayFrom;
      const clipDurationMs = Math.max(0, displayTo - displayFrom);
      if (clipDurationMs > 0) {
        const outputMs = computeOutputTimeFromSourceTime(speedTrack, sourceMs, clipDurationMs);
        return chosenFrom + Math.max(0, Math.min(outputMs, clipDurationMs));
      }
      // Fall through to scalar path if duration degenerate
    }

    // No keyframed speed: handle constant-rate scalar (details.timeRemap / playbackRate).
    // When the effective rate is 1× these agree and we keep the original fast path.
    const details = chosenClip.details ?? {};
    const playbackRate = typeof (details as Record<string, unknown>).playbackRate === "number"
      ? (details as Record<string, unknown>).playbackRate as number
      : 1;
    const timeRemapPct = typeof (details as Record<string, unknown>).timeRemap === "number"
      ? (details as Record<string, unknown>).timeRemap as number
      : undefined;

    let effectiveRate = playbackRate;
    if (typeof timeRemapPct === "number") effectiveRate *= timeRemapPct / 100;

    // Track exists but has zero keyframes — its defaultValue encodes a constant speed
    // that the LUT path would have used. Apply it only when no scalar already covers it.
    if (speedTrack && speedTrack.keyframes.length === 0 && timeRemapPct == null) {
      const def = typeof speedTrack.defaultValue === "number" ? speedTrack.defaultValue : 100;
      effectiveRate *= def / 100;
    }

    effectiveRate = Math.max(0.0625, effectiveRate);
    if (Math.abs(effectiveRate - 1) > 1e-6) {
      const displayFrom = chosenClip.display?.from ?? 0;
      const displayTo = chosenClip.display?.to ?? displayFrom;
      const clipDurationMs = Math.max(0, displayTo - displayFrom);
      const outputMs = sourceMs / effectiveRate;
      const clamped = clipDurationMs > 0 ? Math.max(0, Math.min(outputMs, clipDurationMs)) : outputMs;
      return chosenFrom + clamped;
    }
  } catch {
    // On any inversion failure, fall back to the legacy linear mapping so
    // playback never stalls — the frame-clock fallback in the caller covers it.
  }

  // Legacy 1× mapping — algebraically consistent with composition's monitor at 1×.
  return chosenFrom + sourceMs;
}
