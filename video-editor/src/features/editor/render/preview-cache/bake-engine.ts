/**
 * preview-cache/bake-engine.ts
 *
 * Fast segment-bake engine.
 *
 * Creates its own hidden <video> elements per clip source.  Never
 * touches the live Composition's video elements — this avoids
 * flickering and black frames in the live preview during bake.
 *
 * The trade-off: GPU effects, transitions, and text masks are NOT
 * baked (we draw the raw video frames).  The cached entry is
 * therefore only "green" for plain video and "yellow" for effects.
 */
import type { Project, Clip } from "../../engine/engine-core";
import { engineStore } from "../../engine/engine-core";
import { createClipFilter, filterActiveClipsWithState } from "../../player/filter-active-clips";
import { dbg, dbgThrottled } from "../../utils/debug-logger";
import { loadFonts } from "../../utils/fonts";
import type { FidelityPolicy } from "./types";
import { TransitionTrace, FrameBudgetDetector } from "../transition-debug";

// Effects that the fast OffscreenCanvas bake path cannot reproduce.
// When any active clip carries one of these, the bake must fall back
// to the slow Remotion path.  Matches HEAVY_EFFECT_KINDS in
// segment-planner.ts and GPU_ONLY_EFFECTS in player.tsx.
const GPU_EFFECT_KINDS = new Set([
  "lumetri-color",
  "hsl-secondary",
  "asc-cdl",
  "color-balance",
  "tint",
  "extract",
  "sharpen",
  "camera-blur",
  "gaussian-blur",
  "directional-blur",
  "reduce-interlace-flicker",
  "unsharp-mask",
  "radial-blur",
  "displacement-map",
  "motion-blur",
]);

/**
 * PRODUCT DECISION: Text/caption rendering path
 *
 * Controlled by FidelityPolicy parameter:
 *   "draft"       — Canvas 2D approximation (fast, misses animations)
 *   "high-quality" — skip here, Remotion handles (perfect, slower)
 *
 * This is NOT hardcoded.  The caller decides per-bake.
 * Default: "draft" for backward compatibility.
 */

function pickMime(): string {
  if (typeof MediaRecorder === "undefined") return "video/webm";
  const candidates = [
    "video/webm;codecs=vp9",
    "video/webm;codecs=vp8",
    "video/webm",
  ];
  for (const m of candidates) {
    if (MediaRecorder.isTypeSupported(m)) return m;
  }
  return "video/webm";
}

/**
 * Font loading cache — avoids re-loading the same font for every frame.
 * Key is `${family}|${url}`.
 */
const fontLoadCache = new Set<string>();

/**
 * Ensure a font is loaded for Canvas 2D text rendering.
 * Uses document.fonts.load() which is non-blocking and cached by the browser.
 */
async function ensureFont(family: string, url?: string, size?: number): Promise<void> {
  if (!family) return;
  const key = `${family}|${url ?? ""}`;
  if (fontLoadCache.has(key)) return;

  // Load from URL if provided (custom font)
  if (url) {
    try {
      await loadFonts([{ family, url }]);
    } catch {
      // Fallback to system font
    }
  }

  // Probe the font with a specific size to force the browser to load it
  const probeSize = size || 48;
  try {
    await document.fonts.load(`${probeSize}px "${family}"`);
  } catch {
    // Ignore — will fall back to default font
  }

  fontLoadCache.add(key);
}

/**
 * Draw text/caption overlays onto the canvas for a single frame.
 * This replicates what the Remotion Composition tree does for text
 * clips, but using Canvas 2D API directly — much cheaper than
 * mounting a hidden Remotion Player.
 */
function drawTextOverlays(
  ctx: CanvasRenderingContext2D,
  activeClips: Array<any>,
  tMs: number,
  canvasWidth: number,
  canvasHeight: number,
): void {
  for (const clip of activeClips) {
    if (clip.type !== "text" && clip.type !== "caption") continue;

    const details = clip.details ?? {};
    const text = details.text ?? "";
    if (!text) continue;

    const transform = clip.transform ?? {};
    const x = transform.x ?? 0;
    const y = transform.y ?? 0;
    const opacity = transform.opacity ?? 1;
    const scaleX = transform.scaleX ?? 1;
    const scaleY = transform.scaleY ?? 1;
    const rotate = transform.rotate ?? 0;

    if (opacity <= 0) continue;

    const fontSize = details.fontSize ?? 48;
    const fontFamily = details.fontFamily ?? "sans-serif";
    const color = details.color ?? "#ffffff";
    const textAlign = details.textAlign ?? "center";
    const borderWidth = details.borderWidth ?? 0;
    const borderColor = details.borderColor ?? "#000000";
    const shadow = details.boxShadow;

    ctx.save();

    // Apply transform
    const cx = canvasWidth / 2 + x;
    const cy = canvasHeight / 2 + y;
    ctx.translate(cx, cy);
    if (rotate) ctx.rotate((rotate * Math.PI) / 180);
    ctx.scale(scaleX, scaleY);
    ctx.globalAlpha = opacity;

    // Font setup
    const fontStr = `${fontSize}px "${fontFamily}"`;
    ctx.font = fontStr;
    ctx.textAlign = textAlign;
    ctx.textBaseline = "middle";

    // Word wrap: split text into lines that fit within canvasWidth * 0.8
    const maxWidth = canvasWidth * 0.8;
    const lines = wrapText(ctx, text, maxWidth);

    const lineHeight = fontSize * 1.2;
    const totalHeight = lines.length * lineHeight;
    const startY = -totalHeight / 2 + lineHeight / 2;

    for (let i = 0; i < lines.length; i++) {
      const ly = startY + i * lineHeight;

      // Text shadow
      if (shadow && (shadow.blur ?? 0) > 0) {
        ctx.shadowColor = shadow.color ?? "rgba(0,0,0,0.5)";
        ctx.shadowBlur = shadow.blur;
        ctx.shadowOffsetX = shadow.x ?? 0;
        ctx.shadowOffsetY = shadow.y ?? 0;
      }

      // Text stroke (border)
      if (borderWidth > 0) {
        ctx.strokeStyle = borderColor;
        ctx.lineWidth = borderWidth * 2;
        ctx.lineJoin = "round";
        ctx.strokeText(lines[i], 0, ly);
      }

      // Text fill
      ctx.shadowColor = "transparent";
      ctx.shadowBlur = 0;
      ctx.shadowOffsetX = 0;
      ctx.shadowOffsetY = 0;
      ctx.fillStyle = color;
      ctx.fillText(lines[i], 0, ly);
    }

    ctx.restore();
  }
}

/**
 * Simple word-wrap: break text into lines that fit within maxWidth.
 */
function wrapText(
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number,
): string[] {
  const paragraphs = text.split("\n");
  const lines: string[] = [];

  for (const para of paragraphs) {
    if (!para) { lines.push(""); continue; }
    const words = para.split(" ");
    let currentLine = "";

    for (const word of words) {
      const testLine = currentLine ? `${currentLine} ${word}` : word;
      const metrics = ctx.measureText(testLine);
      if (metrics.width > maxWidth && currentLine) {
        lines.push(currentLine);
        currentLine = word;
      } else {
        currentLine = testLine;
      }
    }
    if (currentLine) lines.push(currentLine);
  }

  return lines.length > 0 ? lines : [""];
}

/**
 * Create a hidden <video> element for a clip source.  These are
 * owned by the baker and never interfere with the live player.
 */
function createBakeVideo(src: string): Promise<HTMLVideoElement> {
  return new Promise((resolve) => {
    const vid = document.createElement("video");
    vid.src = src;
    vid.muted = true;
    vid.preload = "auto";
    // Hidden from view but in the DOM so the browser can decode.
    vid.style.cssText = "position:absolute;left:-9999px;width:1px;height:1px;opacity:0;pointer-events:none";
    document.body.appendChild(vid);

    // Wait for at least enough metadata + one decoded frame before returning.
    const done = () => {
      vid.removeEventListener("loadeddata", done);
      vid.removeEventListener("error", done);
      resolve(vid);
    };
    vid.addEventListener("loadeddata", done);
    vid.addEventListener("error", done);
    // Fallback if event never fires (corrupt src, etc.)
    setTimeout(done, 2000);
  });
}

function yieldToBrowser(): Promise<void> {
  return new Promise<void>((resolve) => {
    if (typeof (globalThis as any).requestIdleCallback === "function") {
      (globalThis as any).requestIdleCallback(() => resolve());
    } else {
      setTimeout(resolve, 0);
    }
  });
}

/**
 * Sleep until the wall clock reaches 	argetMs.  Used to pace the
 * fast-bake loop at exactly the requested fps so the output webm's
 * duration matches the timeline duration.
 */
function waitUntil(targetMs: number): Promise<void> {
  return new Promise<void>((resolve) => {
    const delay = targetMs - performance.now();
    if (delay <= 0) {
      resolve();
      return;
    }
    setTimeout(resolve, delay);
  });
}

export interface BakeFrameOptions {
  startMs: number;
  endMs: number;
  width: number;
  height: number;
  fps: number;
  signal: AbortSignal;
  /**
   * Rendering fidelity policy.
   * "draft" — render text overlays via Canvas 2D (fast, approximate)
   * "high-quality" — skip text overlays here, let Remotion handle them
   */
  fidelity?: FidelityPolicy;
  onProgress?: (info: { frame: number; totalFrames: number; fraction: number }) => void;
}

export interface BakeFrameResult {
  blob: Blob;
  mimeType: string;
}

export async function bakeSegmentFrames(state: Project, opts: BakeFrameOptions): Promise<BakeFrameResult> {
  if (typeof window === "undefined" || typeof document === "undefined") {
    throw new Error("bakeSegmentFrames must run in a browser context");
  }
  if (opts.endMs <= opts.startMs) {
    throw new Error("endMs must be > startMs");
  }
  if (opts.signal.aborted) {
    throw new DOMException("aborted", "AbortError");
  }

  dbg("bake", `bakeSegmentFrames: START`, {
    startMs: opts.startMs,
    endMs: opts.endMs,
    durationMs: opts.endMs - opts.startMs,
    width: opts.width,
    height: opts.height,
    fps: opts.fps,
  });

  const canvas = document.createElement("canvas");
  canvas.width = opts.width;
  canvas.height = opts.height;

  // Append to a hidden container so captureStream() works reliably
  // in all browsers (some require the canvas to be in the DOM).
  const hiddenContainer = document.createElement("div");
  hiddenContainer.style.cssText = "position:absolute;left:-9999px;top:-9999px;width:0;height:0;overflow:hidden";
  hiddenContainer.appendChild(canvas);
  document.body.appendChild(hiddenContainer);

  const ctx = canvas.getContext("2d", { alpha: false, desynchronized: true }) as
    | CanvasRenderingContext2D
    | null;
  if (!ctx) throw new Error("2D context not available for bake");

  // captureStream(0) means 'manual frame mode' -- we drive the
  // recorder's frame clock ourselves by calling track.requestFrame()
  // immediately after each draw.  This is the only way to make
  // the output webm's duration match (endMs - startMs) exactly,
  // regardless of how slow the loop is.  captureStream(fps) ties
  // capture to the canvas's rAF cadence, which is decoupled from
  // our draw loop and produces a webm that is LONGER than the
  // timeline when the loop is slow -- that is the 'stretched /
  // slow-motion' preview the user saw.
  const stream = (canvas as any).captureStream(0) as MediaStream;
  const videoTrack = stream.getVideoTracks()[0] as
    | (MediaStreamTrack & { requestFrame?: () => void })
    | undefined;
  const mime = pickMime();
  const rec = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 8_000_000 });
  const chunks: Blob[] = [];
  rec.ondataavailable = (e) => {
    if (e.data && e.data.size > 0) chunks.push(e.data);
  };
  const stopped = new Promise<Blob>((resolve, reject) => {
    rec.onstop = () => resolve(new Blob(chunks, { type: mime }));
    rec.onerror = (ev: any) =>
      reject(new Error(ev?.error?.message ?? "MediaRecorder error"));
  });
  const onAbort = () => {
    try { rec.stop(); } catch { /* ignore */ }
  };
  opts.signal.addEventListener("abort", onAbort);

  rec.start(50);

  const totalFrames = Math.max(1, Math.round(((opts.endMs - opts.startMs) / 1000) * opts.fps));
  const stepMs = 1000 / opts.fps;
  const transitions = Object.values(state.transitions ?? {});
  // Wall-clock anchor for pacing the loop at exactly fps Hz.
  const bakeStart = performance.now();

  // Own hidden <video> elements per clip — never touch live elements.
  const bakeVideos = new Map<string, HTMLVideoElement>();

  async function getOrCreateBakeVideo(clip: any): Promise<HTMLVideoElement | null> {
    const clipId = clip.id as string;
    const existing = bakeVideos.get(clipId);
    if (existing) return existing;
    const src = clip.details?.src as string | undefined;
    if (!src) return null;
    const vid = await createBakeVideo(src);
    bakeVideos.set(clipId, vid);
    return vid;
  }

  // Pre-load fonts used by text/caption clips in this segment.
  // This ensures Canvas 2D can measureText() accurately on the first frame.
  const textClips = Object.values(state.clips).filter(
    (c) => (c.type === "text" || c.type === "caption") &&
      (c as any).display.from < opts.endMs && (c as any).display.to > opts.startMs,
  );
  if (textClips.length > 0) {
    const fontPromises = textClips.map((clip) => {
      const details = (clip as any).details ?? {};
      return ensureFont(
        details.fontFamily ?? "sans-serif",
        details.fontUrl,
        details.fontSize ?? 48,
      );
    });
    await Promise.all(fontPromises);
  }

  try {
    const clipFilter = createClipFilter();
    const budget = new FrameBudgetDetector({ fps: opts.fps, multiplier: 2.0 });
    for (let f = 0; f < totalFrames; f++) {
      if (opts.signal.aborted) break;
      const tMs = opts.startMs + f * stepMs;

      // Create trace for this frame
      const frameTrace = new TransitionTrace({
        transitionId: `bake_${f}`,
        kind: "bake-frame",
      });

      const frameStart = performance.now();

      frameTrace.start("Active Clips Selection");
      const allClips = Object.values(state.clips);
      const active = filterActiveClipsWithState(
        allClips as any,
        transitions as any,
        tMs,
        clipFilter,
      );
      frameTrace.end("success");

      // Safety check: if any active clip has GPU-only effects that
      // the fast path cannot reproduce, abort immediately so the
      // caller falls back to the slow Remotion renderer.
      for (const clip of active) {
        const effects = (clip as any).appliedEffects as
          | Array<{ kind: string; enabled?: boolean; params?: { __muted?: boolean } }>
          | undefined;
        if (!effects) continue;
        for (const e of effects) {
          if (e.enabled !== false && GPU_EFFECT_KINDS.has(e.kind) && !e.params?.__muted) {
            dbg("bake", `BAKE: ABORT — GPU effect detected in frame`, {
              frame: f + 1,
              timeMs: tMs.toFixed(1),
              clipId: clip.id,
              effectKind: e.kind,
            });
            throw new Error(
              `GPU effect "${e.kind}" active at ${tMs.toFixed(0)}ms — fast bake cannot reproduce, falling back to slow path`,
            );
          }
        }
      }

      dbgThrottled("bake", `BAKE FRAME`, {
        frame: f + 1,
        totalFrames,
        timeMs: tMs.toFixed(1),
        activeClips: active.map(c => c.id),
        activeClipCount: active.length,
      });

      (ctx as any).fillStyle = "#000";
      (ctx as any).fillRect(0, 0, opts.width, opts.height);

      for (const clip of active) {
        if ((clip as any).type !== "video") continue;
        const clipStart = performance.now();

        frameTrace.start(`Video Draw: ${clip.id}`);
        const el = await getOrCreateBakeVideo(clip as any);
        if (!el) {
          frameTrace.end("failed", "No video element");
          dbg("bake", `BAKE: SKIP clip (no video element)`, {
            clipId: clip.id,
            type: (clip as any).type,
          });
          continue;
        }
        const trimFrom = (clip as any).trim?.from ?? 0;
        const localMs = tMs - (clip as any).display.from;
        const srcSec = (trimFrom + localMs) / 1000;

        // If the element is already close and ready, draw immediately.
        const drift = Math.abs((el.currentTime ?? 0) - srcSec);
        if (drift <= 0.5 && el.readyState >= 2) {
          try { (ctx as any).drawImage(el, 0, 0, opts.width, opts.height); } catch (e) { console.warn("[bake] drawImage (fast path) failed:", e); }
          frameTrace.end("success");
          dbgThrottled("bake", `BAKE: drew frame (fast path)`, {
            clipId: clip.id,
            srcSec: srcSec.toFixed(3),
            drift: drift.toFixed(3),
            readyState: el.readyState,
          });
          continue;
        }

        // Seek our own hidden element (never touches the live player).
        frameTrace.waitingFor("Video Decode");
        dbgThrottled("bake", `BAKE: seeking video`, {
          clipId: clip.id,
          from: el.currentTime?.toFixed(3),
          to: srcSec.toFixed(3),
          drift: drift.toFixed(3),
          readyState: el.readyState,
        });
        try { el.currentTime = srcSec; } catch { continue; }

        // Wait for the decoder to finish seeking.
        await new Promise<void>((resolve) => {
          let done = false;
          const cleanup = () => {
            if (!done) {
              done = true;
              el.removeEventListener("seeked", onSeeked);
              resolve();
            }
          };
          const onSeeked = () => {
            // Wait one frame for the decoder to finish.
            requestAnimationFrame(() => setTimeout(cleanup, 16));
          };
          el.addEventListener("seeked", onSeeked);
          setTimeout(cleanup, 300);
        });

        if (el.readyState >= 2) {
          try { (ctx as any).drawImage(el, 0, 0, opts.width, opts.height); } catch (e) { console.warn("[bake] drawImage (seek path) failed:", e); }
        }
        frameTrace.end("success");
      }

      // Draw text/caption overlays on top of the video frames.
      // Conditional on fidelity: "draft" renders via Canvas 2D,
      // "high-quality" skips here (Remotion handles them in slow path).
      frameTrace.start("Text Overlays");
      const renderTextInFastPath = opts.fidelity !== "high-quality";
      if (renderTextInFastPath && textClips.length > 0) {
        const activeText = active.filter(
          (c: any) => c.type === "text" || c.type === "caption",
        );
        if (activeText.length > 0) {
          drawTextOverlays(ctx, activeText, tMs, opts.width, opts.height);
        }
      }
      frameTrace.end("success");

      frameTrace.start("Frame Capture");
      opts.onProgress?.({
        frame: f + 1,
        totalFrames,
        fraction: (f + 1) / totalFrames,
      });

      // Hand the freshly drawn frame to the recorder.  This makes the
      // webm exactly (totalFrames / fps) seconds long regardless of
      // how slow the loop ran.
      if (videoTrack?.requestFrame) videoTrack.requestFrame();
      frameTrace.end("success");

      // Record frame time and check budget
      const frameTime = performance.now() - frameStart;
      frameTrace.recordFrame(frameTime, budget.budgetMs);

      // Print lifecycle for first frame, last frame, and over-budget frames
      if (f === 0 || f === totalFrames - 1 || frameTime > budget.budgetMs) {
        frameTrace.printLifecycle();
      }

      // Pace the loop at exactly fps Hz so the output webm matches
      // the timeline duration.  If we are behind, skip the wait.
      const frameStartWall = bakeStart + f * stepMs;
      if (performance.now() < frameStartWall) {
        await waitUntil(frameStartWall);
      }

      // Yield every 4 frames so the main thread can service the UI.
      if ((f & 3) === 3) await yieldToBrowser();
    }
  } finally {
    try { rec.stop(); } catch { /* ignore */ }
    opts.signal.removeEventListener("abort", onAbort);
    // Clean up all hidden elements.
    try { hiddenContainer.remove(); } catch { /* ignore */ }
    for (const vid of bakeVideos.values()) {
      try { vid.src = ""; vid.remove(); } catch { /* ignore */ }
    }
    bakeVideos.clear();
  }

  const blob = await stopped.catch(
    () => new Blob([], { type: mime }),
  );

  dbg("bake", `bakeSegmentFrames: DONE`, {
    blobSize: blob.size,
    mimeType: mime,
    totalFrames,
    durationMs: opts.endMs - opts.startMs,
  });

  return { blob, mimeType: mime };
}

export function makeBakeFromState(
  startMs: number,
  endMs: number,
  width: number,
  height: number,
  fps: number,
) {
  return async function bake(
    signal: AbortSignal,
    onProgress?: (info: { frame: number; totalFrames: number; fraction: number }) => void,
  ): Promise<Blob> {
    const state = engineStore.getState();
    const result = await bakeSegmentFrames(state, {
      startMs,
      endMs,
      width,
      height,
      fps,
      signal,
      onProgress,
    });
    return result.blob;
  };
}