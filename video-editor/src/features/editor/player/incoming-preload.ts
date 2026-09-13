// incoming-preload.ts
//
// Media-pipeline warm-up for clip boundaries (Change C — now justified).
//
// renderMs (composition Profiler) proved the 57-177ms FRAME SKIP stalls are
// outside React render. The seam storm coincides with the cut, and at a plain
// cut Remotion's <Sequence> only renders the INCOMING clip from its startFrame,
// so its <video> cold-mounts exactly at the boundary: mount → fetch → demux →
// seek → decode first keyframe, synchronously on the main thread.
//
// This warms that pipeline AHEAD of the boundary: an invisible, in-memory
// <video> element for the incoming clip is created ~1s before its start frame,
// fetches + demuxes the source, and seeks to the rollover source time so the
// decoder has prepared the keyframe Remotion's real <video> needs on mount.
// Same technique as @remotion/preload's preloadVideo(), implemented without a
// dependency. Operates entirely off-DOM — it must NOT affect the measured
// FRAME SKIP/renderMs numbers (it only runs near boundaries and adds no layout
// work to the composition render path).
//
// Only bellows from here are dbg("player", "PRELOAD ...") lines per preload,
// which are rate-limited to real events (not per-frame).

import { dbg } from "../utils/debug-logger";

type IncomingPreload = {
  el: HTMLVideoElement;
  clipId: string;
  src: string;
  targetSec: number;
};

const _active = new Map<string, IncomingPreload>();

export function preloadIncomingVideo(
  clipId: string,
  src: string,
  targetSec: number,
): void {
  if (!src || typeof window === "undefined") return;
  const existing = _active.get(clipId);
  if (existing && existing.src === src) return; // already warm for this src
  if (existing) releaseIncomingPreload(clipId);

  const el = document.createElement("video");
  el.muted = true;
  el.playsInline = true;
  el.preload = "auto";
  el.setAttribute("crossorigin", "anonymous");
  el.style.display = "none";
  // Seek once metadata is known so the decoder prepares this keyframe.
  // If it errors (blob URL revokes etc.) the fetch/demux still happened.
  el.addEventListener(
    "loadedmetadata",
    () => {
      try {
        el.currentTime = Math.max(0, targetSec);
        el.pause();
      } catch {
        // Non-fatal — fetch/demux warm-up is the main win.
      }
    },
    { once: true },
  );
  el.src = src;
  el.load();

  _active.set(clipId, { el, clipId, src, targetSec });
  dbg("player", `PRELOAD incoming clip`, {
    clipId,
    targetMs: +(targetSec * 1000).toFixed(0),
    src: src.slice(0, 64),
  });
}

export function releaseIncomingPreload(clipId: string): void {
  const h = _active.get(clipId);
  if (!h) return;
  try {
    h.el.pause();
    h.el.removeAttribute("src");
    h.el.load();
  } catch {
    // Ignore teardown errors
  }
  _active.delete(clipId);
}

export function releaseAllIncomingPreloads(): void {
  for (const id of Array.from(_active.keys())) releaseIncomingPreload(id);
}

export function incomingPreloadCount(): number {
  return _active.size;
}

// ── Readiness accessors (plain-cut handoff, Fix 2) ────────────────────────
// The real Remotion <video> for an incoming clip is NOT mounted while the
// playhead is frozen pre-seam, so its readiness can't be probed directly. The
// off-DOM warm-up <video> shares the same src and is the reliable stand-in:
// once it reaches readyState>=2 the decoder has warmed the keyframe, so the
// real element will paint immediately on resume.
export function getIncomingPreload(
  clipId: string,
): IncomingPreload | undefined {
  return _active.get(clipId);
}

export function isIncomingPreloadReady(clipId: string): boolean {
  const h = _active.get(clipId);
  if (!h) return false;
  return h.el.readyState >= 2;
}

// ── Edit-driven warm-up (post-edit, not Play-time) ─────────────────────────
// A split/trim/ripple/delete gives the touched clips NEW nanoid() IDs, so each
// is a brand-new <video> the next time the playhead reaches it — the strongest
// reason playback is worst right after edits. Calling this immediately after
// any mutation warms the upcoming clips BEFORE the user presses Play. Reuses
// the same in-memory decode pipeline as the boundary pre-roll (preload
// dedups by clipId+src, so repeated calls are no-ops). Bounded to N clips and
// horizonMs ahead to keep memory flat.

const MAX_EDIT_PRELOADS = 5;
const EDIT_HORIZON_MS = 8000;

export function preloadAdjacentVideos(
  clips: Record<string, unknown>,
  playheadMs: number,
  horizonMs: number = EDIT_HORIZON_MS,
): void {
  const candidates: { id: string; src: string; targetSec: number; from: number }[] = [];
  for (const id of Object.keys(clips)) {
    const c = clips[id] as {
      type?: string;
      display?: { from?: number; to?: number };
      trim?: { from?: number };
      details?: { src?: string };
    };
    if (c?.type !== "video") continue;
    const from = c.display?.from ?? 0;
    const to = c.display?.to ?? from;
    const holding = playheadMs >= from && playheadMs < to; // current clip
    if (holding || (from >= playheadMs && from - playheadMs <= horizonMs)) {
      const src = c.details?.src;
      if (!src) continue;
      candidates.push({ id, src, targetSec: (c.trim?.from ?? 0) / 1000, from });
    }
  }
  candidates.sort((a, b) => (a.from <= playheadMs && b.from > playheadMs ? -1 : b.from - a.from));
  for (const cc of candidates.slice(0, MAX_EDIT_PRELOADS)) {
    preloadIncomingVideo(cc.id, cc.src, cc.targetSec);
  }
}

export function reconcilePreloads(validClipIds: Set<string>): void {
  for (const id of Array.from(_active.keys())) {
    if (!validClipIds.has(id)) releaseIncomingPreload(id);
  }
}