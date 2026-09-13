import { getDiagLevel, DiagLevel } from "../render/diagnostics";

/**
 * get-clip-source.ts
 * Finds the correct DOM element for capturing a clip's current frame.
 * Handles GPU-graded clips (canvas), raw video, and images.
 * Also captures CSS filters/transforms from the container div so the
 * transition compositor can bake them into source textures.
 */

/**
 * Find the media element for a clip that can be used as a WebGL texture source.
 * Returns the element plus CSS filter/transform info from the container div,
 * so the compositor can bake visual effects into the captured frame.
 */
// ── Cut-window timing instrumentation (playback-stall investigation) ──
// Cumulative counters so a caller can snapshot deltas around a single
// per-frame operation (e.g. the renderability census) and attribute the
// main-thread cost to getClipSourceElement / probeClipSourceDom.
let _gscCount = 0;
let _gscMs = 0;
let _probeCount = 0;
let _probeMs = 0;
export function getClipSourceCounters() {
  return { count: _gscCount, ms: _gscMs, probeCount: _probeCount, probeMs: _probeMs };
}
const _perfNow = () =>
  typeof performance !== "undefined" ? performance.now() : 0;

// ── Cut-handoff identity registry ──
// Assigns a stable per-element id the first time a media element is observed
// for a clip, so a later probe can detect a REMOUNT (a fresh element at a cut)
// and measure how long that element has existed (elementAgeMs). Keyed by the
// element's identity, not by clipId, so a remounted <video> for the same clip
// receives a NEW id — exactly the "Clip A #123 vs Clip B #456" proof.
let _vidCounter = 0;
const _elVidId = new WeakMap<Element, number>();
const _vidMountedAt = new Map<number, number>();

function observeElementIdentity(el: Element): {
  elementId: number | null;
  elementAgeMs: number | null;
} {
  const existing = _elVidId.get(el);
  let vidId: number;
  if (existing != null) {
    vidId = existing;
  } else {
    vidId = ++_vidCounter;
    _elVidId.set(el, vidId);
    _vidMountedAt.set(vidId, _perfNow());
    try {
      (el as HTMLElement).setAttribute("data-vid-id", String(vidId));
    } catch {
      /* ignore */
    }
  }
  const ageMs = _perfNow() - (_vidMountedAt.get(vidId) ?? _perfNow());
  return { elementId: vidId, elementAgeMs: ageMs };
}

// Leak probe (Issue 2: loop degradation). _vidMountedAt (below) is appended
// on every element observation but never pruned, so its size grows by every
// remounted <video> across loops. Exposed here so [Playback:LOOP-STATE] can
// confirm/deny that growth directly.
export function videoMountRegistrySize(): number {
  return _vidMountedAt.size;
}

export function getClipSourceElement(
  clipId: string,
  clipType: string,
): HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null {
  const t0 = _perfNow();
  try {
    // Look for the outer AbsoluteFill container (base-sequence.tsx)
    // which wraps the inner media element
    const outerContainer =
      document.querySelector<HTMLElement>(`.designcombo-scene-item.id-${clipId}`);
    const innerContainer =
      document.querySelector<HTMLElement>(`.video-${clipId}`) ??
      document.querySelector<HTMLElement>(`.image-${clipId}`);

    const container = outerContainer ?? innerContainer;
    if (!container) return null;

    // GPU-graded video: the visible output is a <canvas data-scope-source="gpu">
    const gpuCanvas = container.querySelector<HTMLCanvasElement>(
      'canvas[data-scope-source="gpu"]',
    );
    if (gpuCanvas) return gpuCanvas;

    // Raw video element
    if (clipType === "video") {
      const video = container.querySelector<HTMLVideoElement>("video");
      if (video && video.readyState >= 2) return video;
    }

    // Image element
    if (clipType === "image") {
      const img = container.querySelector<HTMLImageElement>("img");
      if (img && img.complete) return img;
    }

    return null;
  } finally {
    _gscCount++;
    _gscMs += _perfNow() - t0;
  }
}

/**
 * Raw DOM probe used to diagnose black frames at plain cuts.
 *
 * Unlike `getClipSourceElement` (which returns null for a video whose
 * `readyState < 2`, collapsing "unmounted" and "mounted-but-not-ready" into
 * the same null), this always reports whether the media element is *present*
 * in the DOM and its full playback state — so the two failure modes can be
 * told apart:
 *   - elementExists=false  -> outgoing clip was torn down (Case A)
 *   - elementExists=true, readyState>=2, videoWidth>0, but still black -> the
 *     element survived but Remotion blanks past endAt (Case B)
 */
export interface ClipSourceProbe {
  containerExists: boolean;
  elementKind: "none" | "video" | "image" | "canvas" | "unknown";
  elementExists: boolean;
  currentSrc: string | null;
  networkState: number | null;
  readyState: number | null;
  seeking: boolean | null;
  paused: boolean | null;
  ended: boolean | null;
  currentTime: number | null;
  duration: number | null;
  videoWidth: number | null;
  videoHeight: number | null;
  naturalWidth: number | null;
  naturalHeight: number | null;
  complete: boolean | null;
  paintRectWidth: number;
  paintRectHeight: number;
  computedOpacity: string | null;
  computedVisibility: string | null;
  // Cut-handoff identity: stable per-element id + how long the element has
  // existed. Used to prove a remount at a cut and whether decode could warm up.
  elementId: number | null;
  elementAgeMs: number | null;
}

export function probeClipSourceDom(
  clipId: string,
  clipType: string,
): ClipSourceProbe {
  const t0 = _perfNow();
  try {
  const outer =
    document.querySelector<HTMLElement>(
      `.designcombo-scene-item.id-${clipId}`,
    ) ??
    document.querySelector<HTMLElement>(`[data-clip-id="${clipId}"]`);
  const inner =
    document.querySelector<HTMLElement>(`.video-${clipId}`) ??
    document.querySelector<HTMLElement>(`.image-${clipId}`);
  const container = outer ?? inner;
  const probe: ClipSourceProbe = {
    containerExists: !!container,
    elementKind: "none",
    elementExists: false,
    currentSrc: null,
    networkState: null,
    readyState: null,
    seeking: null,
    paused: null,
    ended: null,
    currentTime: null,
    duration: null,
    videoWidth: null,
    videoHeight: null,
    naturalWidth: null,
    naturalHeight: null,
    complete: null,
    paintRectWidth: 0,
    paintRectHeight: 0,
    computedOpacity: null,
    computedVisibility: null,
    elementId: null,
    elementAgeMs: null,
  };
  if (!container) return probe;

  const el =
    container.querySelector<HTMLVideoElement>("video") ??
    container.querySelector<HTMLImageElement>("img") ??
    container.querySelector<HTMLCanvasElement>('canvas[data-scope-source="gpu"]') ??
    container.querySelector<HTMLCanvasElement>("canvas");
  if (!el) return probe;

  probe.elementExists = true;
  if (el instanceof HTMLVideoElement) {
    probe.elementKind = "video";
    probe.currentSrc = el.currentSrc || null;
    probe.networkState = el.networkState;
    probe.readyState = el.readyState;
    probe.seeking = el.seeking;
    probe.paused = el.paused;
    probe.ended = el.ended;
    probe.currentTime = el.currentTime;
    probe.duration = el.duration;
    probe.videoWidth = el.videoWidth;
    probe.videoHeight = el.videoHeight;
  } else if (el instanceof HTMLImageElement) {
    probe.elementKind = "image";
    probe.currentSrc = el.currentSrc || null;
    probe.complete = el.complete;
    probe.naturalWidth = el.naturalWidth;
    probe.naturalHeight = el.naturalHeight;
  } else if (el instanceof HTMLCanvasElement) {
    probe.elementKind = "canvas";
    probe.videoWidth = el.width;
    probe.videoHeight = el.height;
  } else {
    probe.elementKind = "unknown";
  }

  // Assign/observe the cut-handoff identity for this media element instance.
  const identity = observeElementIdentity(el);
  probe.elementId = identity.elementId;
  probe.elementAgeMs = identity.elementAgeMs;

  // getBoundingClientRect() + getComputedStyle() force synchronous browser
  // layout and style recalc on EVERY call. That is the janky part of this
  // probe when it runs per clip per frame during playback. Gate it behind
  // VERBOSE diagnostics so normal playback doesn't pay a forced-layout cost
  // each frame; every field the HUD depends on (wrap/vid/rs/seek/ended/w) is
  // a cheap element read above and stays populated at the default level.
  if (getDiagLevel() >= DiagLevel.VERBOSE) {
    const cr = el.getBoundingClientRect();
    probe.paintRectWidth = cr.width;
    probe.paintRectHeight = cr.height;
    const cs = getComputedStyle(el);
    probe.computedOpacity = cs.opacity;
    probe.computedVisibility = cs.visibility;
  }
  return probe;
  } finally {
    _probeCount++;
    _probeMs += _perfNow() - t0;
  }
}

/**
 * Audio-clip DOM probe (plain-cut AUDIO handoff diagnosis).
 *
 * `probeClipSourceDom` only matches video/img/canvas, so it cannot see an
 * <audio> element. This probes the native <audio> mounted by RemotionAudio
 * inside the clip's `[data-clip-id]` container, to attribute an audio seam gap
 * (Audio A ends, Audio B starts slightly later) versus a hold-paused-audio
 * artifact (both audios paused while the seam hold is engaged).
 */
export interface AudioClipProbe {
  elementExists: boolean;
  currentTime: number | null;
  paused: boolean | null;
  readyState: number | null;
  ended: boolean | null;
  duration: number | null;
}

export function probeAudioClipDom(clipId: string): AudioClipProbe {
  const t0 = _perfNow();
  try {
    const container =
      document.querySelector(`.designcombo-scene-item.id-${clipId}`) ??
      document.querySelector(`[data-clip-id="${clipId}"]`);
    const audio = container?.querySelector<HTMLAudioElement>("audio") ?? null;
    if (!audio) {
      return {
        elementExists: false,
        currentTime: null,
        paused: null,
        readyState: null,
        ended: null,
        duration: null,
      };
    }
    return {
      elementExists: true,
      currentTime: audio.currentTime,
      paused: audio.paused,
      readyState: audio.readyState,
      ended: audio.ended,
      duration: audio.duration,
    };
  } finally {
    _probeCount++;
    _probeMs += _perfNow() - t0;
  }
}

/**
 * Paintability gate — the single source of truth for "can this source be shown?".
 *
 * Distinct from proxy readiness (off-DOM preload downloaded) and from a weak
 * readyState check. A frame must actually be decodable AND have real dimensions
 * AND have a valid current time AND not be mid-seek. Every ownership transfer
 * (seam hold, cached<->live handoff) uses this so visibility is never granted
 * before the incoming source can paint a real frame.
 */
export function canPaintFrame(clipId: string): boolean {
  const p = probeClipSourceDom(clipId, "video");
  if (p.elementKind !== "video" || !p.elementExists) return false;
  if ((p.readyState ?? -1) < 2) return false;
  if ((p.videoWidth ?? 0) <= 0 || (p.videoHeight ?? 0) <= 0) return false;
  if (p.seeking === true) return false;
  if (p.currentTime == null || p.currentTime < 0) return false;
  return true;
}

/**
 * Get the container div's CSS filter and transform for a clip.
 *
 * DOM structure for a video clip:
 *   <Sequence from={...}>
 *     <AbsoluteFill className="designcombo-scene-item id-{clipId}" style={calculateContainerStyles(...)}>
 *       <div className="video-item video-{clipId}" style={containerStyle}>
 *         <video /> or <GpuVideoWrapper><video /></GpuVideoWrapper>
 *       </div>
 *     </AbsoluteFill>
 *   </Sequence>
 *
 * The OUTER AbsoluteFill has transforms (scale, rotate, translate) AND base filters.
 * The INNER div has CSS filters (brightness/contrast/saturation) from effect panel.
 *
 * We read from the OUTER container for transforms and from the INNER container for
 * CSS filters (which override/supersede the outer ones).
 */
export function getClipContainerStyles(clipId: string): {
  cssFilter: string;
  cssTransform: string;
  cssTransformOrigin: string;
  containerRect: { width: number; height: number };
} {
  const noResult = { cssFilter: "", cssTransform: "", cssTransformOrigin: "center center", containerRect: { width: 0, height: 0 } };

  // The outer AbsoluteFill has transforms (scale, rotate, position)
  const outerContainer =
    document.querySelector<HTMLElement>(`.designcombo-scene-item.id-${clipId}`);

  // The inner div has CSS filters from effects (brightness, contrast, saturation)
  const innerContainer =
    document.querySelector<HTMLElement>(`.video-${clipId}`) ??
    document.querySelector<HTMLElement>(`.image-${clipId}`);

  if (!outerContainer && !innerContainer) return noResult;

  // Read transforms from outer container
  let cssTransform = "";
  let cssTransformOrigin = "center center";
  let containerRect = { width: 0, height: 0 };

  if (outerContainer) {
    const outerComputed = getComputedStyle(outerContainer);
    const outerRect = outerContainer.getBoundingClientRect();
    cssTransform = outerComputed.transform && outerComputed.transform !== "none" ? outerComputed.transform : "";
    cssTransformOrigin = outerComputed.transformOrigin || "center center";
    containerRect = { width: outerRect.width, height: outerRect.height };
  }

  // Read CSS filters from inner container (has the actual effect filters)
  let cssFilter = "";
  if (innerContainer) {
    const innerComputed = getComputedStyle(innerContainer);
    const filter = innerComputed.filter;
    if (filter && filter !== "none") {
      cssFilter = filter;
    }
    // Also get container rect from inner if outer not available
    if (!outerContainer) {
      const innerRect = innerContainer.getBoundingClientRect();
      containerRect = { width: innerRect.width, height: innerRect.height };
    }
  }

  // If inner has no filter, fall back to outer's filter
  if (!cssFilter && outerContainer) {
    const outerComputed = getComputedStyle(outerContainer);
    const filter = outerComputed.filter;
    if (filter && filter !== "none") {
      cssFilter = filter;
    }
  }

  return { cssFilter, cssTransform, cssTransformOrigin, containerRect };
}
