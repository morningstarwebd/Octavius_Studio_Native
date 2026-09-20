/**
 * render/export/frame-renderer.ts — Direct canvas frame capture
 *
 * Draws clips directly to a canvas element — no html-to-image, no React
 * rendering, no DOM serialization. Avoids webpack blob URL resolution
 * errors that occur when html-to-image encounters <video src="blob:...">.
 *
 * The live editor is never touched. All data comes from the frozen snapshot.
 *
 * Uses shared evaluation (preview-evaluation.ts) to ensure parity with Preview.
 */

import type { ExportSnapshot, FrameEncoder } from "./types";
import { evaluateClipAtTime } from "../shared/preview-evaluation";
import { recordEvaluation, recordConsumed, recordRendered } from "../shared/export-tracer";

// ─── Profiling ──────────────────────────────────────────────────────────────

const PROFILE_EVERY_N = 30;

// ─── Media Types ────────────────────────────────────────────────────────────

type MediaKey = `${"video" | "image"}:${string}`;

interface MediaRequest {
  src: string;
  type: "video" | "image";
}

interface PreloadResult {
  request: MediaRequest;
  success: boolean;
  error?: Error;
}

// ─── Media Cache ────────────────────────────────────────────────────────────

interface MediaCache {
  get(request: MediaRequest): HTMLVideoElement | HTMLImageElement | undefined;
  put(request: MediaRequest, el: HTMLVideoElement | HTMLImageElement): void;
  has(request: MediaRequest): boolean;
}

function createMediaCache(): MediaCache {
  const store = new Map<MediaKey, HTMLVideoElement | HTMLImageElement>();
  return {
    get(req) { return store.get(`${req.type}:${req.src}`); },
    put(req, el) { store.set(`${req.type}:${req.src}`, el); },
    has(req) { return store.has(`${req.type}:${req.src}`); },
  };
}

// ─── Media Loading ──────────────────────────────────────────────────────────

function loadVideo(request: MediaRequest, cache: MediaCache): Promise<HTMLVideoElement> {
  const cached = cache.get(request) as HTMLVideoElement | undefined;
  if (cached && cached.readyState >= 1) return Promise.resolve(cached);

  return new Promise((resolve, reject) => {
    const video = document.createElement("video");
    video.src = request.src;
    video.muted = true;
    if (!request.src.startsWith("blob:")) {
      video.crossOrigin = "anonymous";
    }
    video.preload = "auto";
    video.onloadeddata = () => {
      cache.put(request, video);
      resolve(video);
    };
    video.onerror = () => reject(new Error(`Failed to load video: ${request.src}`));
  });
}

function loadImage(request: MediaRequest, cache: MediaCache): Promise<HTMLImageElement> {
  const cached = cache.get(request) as HTMLImageElement | undefined;
  if (cached && cached.complete) return Promise.resolve(cached);

  return new Promise((resolve, reject) => {
    const img = document.createElement("img");
    if (!request.src.startsWith("blob:")) {
      img.crossOrigin = "anonymous";
    }
    img.src = request.src;
    img.onload = () => {
      cache.put(request, img);
      resolve(img);
    };
    img.onerror = () => reject(new Error(`Failed to load image: ${request.src}`));
  });
}

function seekVideo(video: HTMLVideoElement, timeMs: number): Promise<void> {
  const timeSec = timeMs / 1000;
  if (Math.abs(video.currentTime - timeSec) < 0.01) return Promise.resolve();

  return new Promise((resolve) => {
    const onSeeked = () => {
      video.removeEventListener("seeked", onSeeked);
      resolve();
    };
    video.addEventListener("seeked", onSeeked);
    video.currentTime = timeSec;
  });
}

// ─── Media Pipeline ─────────────────────────────────────────────────────────

function collectMediaRequests(snapshot: ExportSnapshot): MediaRequest[] {
  const requests: MediaRequest[] = [];
  const seen = new Set<MediaKey>();

  const bg = snapshot.background;
  if (bg?.type === "image" && bg.value) {
    const key: MediaKey = `image:${bg.value}`;
    if (!seen.has(key)) {
      seen.add(key);
      requests.push({ src: bg.value, type: "image" });
    }
  }

  for (const clip of snapshot.clips) {
    if (clip.type !== "video" && clip.type !== "image") continue;
    const src = clip.details.src as string;
    if (!src) continue;
    const key: MediaKey = `${clip.type}:${src}`;
    if (seen.has(key)) continue;
    seen.add(key);
    requests.push({ src, type: clip.type });
  }

  return requests;
}

async function preloadMedia(
  requests: MediaRequest[],
  cache: MediaCache
): Promise<PreloadResult[]> {
  const preloadStart = performance.now();

  const results: PreloadResult[] = await Promise.all(
    requests.map(async (req) => {
      try {
        if (req.type === "video") {
          await loadVideo(req, cache);
        } else {
          await loadImage(req, cache);
        }
        return { request: req, success: true };
      } catch (e) {
        return { request: req, success: false, error: e as Error };
      }
    })
  );

  const preloadMs = performance.now() - preloadStart;
  const succeeded = results.filter((r) => r.success);
  const failed = results.filter((r) => !r.success);
  const imageCount = succeeded.filter((r) => r.request.type === "image").length;
  const videoCount = succeeded.filter((r) => r.request.type === "video").length;

  console.log(`[FrameRenderer] Preload summary:`);
  console.log(`  Images: ${imageCount} loaded`);
  console.log(`  Videos: ${videoCount} loaded`);
  console.log(`  Failed: ${failed.length}`);
  console.log(`  Time: ${preloadMs.toFixed(0)}ms`);

  if (failed.length > 0) {
    for (const f of failed) {
      console.error(`  [FAIL] ${f.request.type}: ${f.request.src}`, f.error?.message);
    }
  }

  return results;
}

function validateMedia(
  requests: MediaRequest[],
  cache: MediaCache
): void {
  const missing: MediaRequest[] = [];

  for (const req of requests) {
    if (!cache.has(req)) {
      missing.push(req);
      continue;
    }

    const el = cache.get(req);
    if (req.type === "image") {
      if (!(el as HTMLImageElement).complete) {
        missing.push(req);
      }
    } else {
      if ((el as HTMLVideoElement).readyState < 1) {
        missing.push(req);
      }
    }
  }

  if (missing.length > 0) {
    const summary = missing.map((r) => `${r.type}:${r.src}`).join(", ");
    throw new Error(`Media validation failed for ${missing.length} item(s): ${summary}`);
  }

  console.log(`[FrameRenderer] Media validation passed`);
}

// ─── Canvas Capture ─────────────────────────────────────────────────────────

async function captureFrameToCanvas(
  snapshot: ExportSnapshot,
  timeMs: number,
  cache: MediaCache,
  canvas: HTMLCanvasElement
): Promise<void> {
  const ctx = canvas.getContext("2d")!;
  const { width, height } = canvas;

  const bg = snapshot.background;
  if (bg?.type === "image" && bg.value) {
    const bgImg = cache.get({ src: bg.value, type: "image" }) as HTMLImageElement | undefined;
    if (!bgImg) {
      throw new Error(`Background image not preloaded: ${bg.value}`);
    }
    ctx.drawImage(bgImg, 0, 0, width, height);
  } else {
    ctx.fillStyle = bg?.value || "#000000";
    ctx.fillRect(0, 0, width, height);
  }

  const expandMergedClips = (clips: typeof snapshot.clips): typeof snapshot.clips => {
    const result: typeof snapshot.clips = [];
    for (const clip of clips) {
      if (clip.isMerged && clip.mergedClipData) {
        const expandChild = (child: typeof clips[number]) => {
          if (child.isMerged && child.mergedClipData) {
            for (const grandchild of child.mergedClipData) {
              expandChild(grandchild);
            }
          } else {
            result.push(child);
          }
        };
        for (const child of clip.mergedClipData) {
          expandChild(child);
        }
      } else {
        result.push(clip);
      }
    }
    return result;
  };

  const expandedClips = expandMergedClips(snapshot.clips);
  const visibleClips = expandedClips.filter((clip) => {
    return timeMs >= clip.display.from && timeMs < clip.display.to;
  });

  const sortedTracks = [...snapshot.tracks].sort((a, b) => a.order - b.order);
  const trackOrderMap = new Map(sortedTracks.map((t, i) => [t.id, i]));

  visibleClips.sort((a, b) => {
    const aOrder = trackOrderMap.get(a.trackId) ?? 0;
    const bOrder = trackOrderMap.get(b.trackId) ?? 0;
    return aOrder - bOrder;
  });

  for (const clip of visibleClips) {
    const clipTimeMs = timeMs - clip.display.from;

    const evaluation = evaluateClipAtTime(clip, timeMs, snapshot);

    const frame = Math.round((timeMs / 1000) * snapshot.fps);
    recordEvaluation(clip.id, frame, evaluation as unknown as Record<string, unknown>);

    ctx.save();

    ctx.globalAlpha = evaluation.opacity;
    recordConsumed(clip.id, frame, "opacity", "globalAlpha");

    if (evaluation.clipPath !== "none") {
      const insetMatch = evaluation.clipPath.match(/inset\((.+)\)/);
      if (insetMatch) {
        const parts = insetMatch[1].split(/\s+/).map(p => parseFloat(p));
        if (parts.length === 4) {
          const [top, right, bottom, left] = parts;
          ctx.beginPath();
          ctx.rect(left, top, width - left - right, height - top - bottom);
          ctx.clip();
          recordConsumed(clip.id, frame, "crop", "clip");
        }
      }
    }

    const { transform } = evaluation;
    ctx.translate(width / 2, height / 2);

    const anchorOffsetX = (transform.anchorX - 0.5) * transform.width;
    const anchorOffsetY = (transform.anchorY - 0.5) * transform.height;
    ctx.translate(-anchorOffsetX, -anchorOffsetY);

    ctx.translate(transform.x, transform.y);
    // Flip parity (Rust composite_block_transform_flip_x): mirror by negating
    // the axis scale. `?? false` keeps legacy snapshots without the flags safe.
    ctx.scale(
      transform.flipX ? -transform.scaleX : transform.scaleX,
      transform.flipY ? -transform.scaleY : transform.scaleY,
    );

    if (transform.rotate !== 0) {
      ctx.rotate((transform.rotate * Math.PI) / 180);
    }

    ctx.translate(-width / 2, -height / 2);
    recordConsumed(clip.id, frame, "transform", "translate/scale/rotate");

    if (evaluation.filter) {
      ctx.filter = evaluation.filter;
      recordConsumed(clip.id, frame, "effects", "filter");
    }

    try {
      switch (clip.type) {
        case "video": {
          const src = clip.details.src as string;
          if (!src) break;
          const video = cache.get({ src, type: "video" }) as HTMLVideoElement | undefined;
          if (!video) {
            throw new Error(`Video not preloaded: ${clip.id} (${src})`);
          }
          await seekVideo(video, clipTimeMs);
          ctx.drawImage(video, 0, 0, width, height);
          break;
        }
        case "image": {
          const src = clip.details.src as string;
          if (!src) break;
          const img = cache.get({ src, type: "image" }) as HTMLImageElement | undefined;
          if (!img) {
            throw new Error(`Image not preloaded: ${clip.id} (${src})`);
          }
          ctx.drawImage(img, 0, 0, width, height);
          break;
        }
        case "text":
        case "caption": {
          const text = (clip.details.text as string) ?? "";
          const typo = evaluation.typography;

          if (typo) {
            const fontSize = typeof typo.fontSize === "number"
              ? typo.fontSize
              : parseFloat(String(typo.fontSize)) || 24;
            const fontWeight = typo.fontWeight || "normal";
            const fontStyle = typo.fontStyle || "normal";
            const fontFamily = typo.fontFamily || "Arial";

            ctx.font = `${fontStyle} ${fontWeight} ${fontSize}px ${fontFamily}`;
            ctx.fillStyle = typo.color;
            ctx.textAlign = typo.textAlign as CanvasTextAlign;
            ctx.textBaseline = "middle";

            if (typo.textShadow && typo.textShadow !== "none") {
              ctx.shadowColor = "rgba(0,0,0,0.5)";
              ctx.shadowBlur = 4;
              ctx.shadowOffsetX = 2;
              ctx.shadowOffsetY = 2;
            }

            if (typo.WebkitTextStroke && typo.WebkitTextStroke !== "none") {
              const strokeParts = typo.WebkitTextStroke.match(/([\d.]+)px\s+(.+)/);
              if (strokeParts) {
                const strokeWidth = parseFloat(strokeParts[1]);
                const strokeColor = strokeParts[2];
                ctx.strokeStyle = strokeColor;
                ctx.lineWidth = strokeWidth * 2;
                ctx.strokeText(text, 0, height / 2, width);
              }
            }

            ctx.fillText(text, 0, height / 2, width);
            recordConsumed(clip.id, frame, "typography", "fillText");

            ctx.shadowColor = "transparent";
            ctx.shadowBlur = 0;
            ctx.shadowOffsetX = 0;
            ctx.shadowOffsetY = 0;
          } else {
            ctx.font = "24px Arial";
            ctx.fillStyle = "#ffffff";
            ctx.textAlign = "center";
            ctx.textBaseline = "middle";
            ctx.fillText(text, 0, height / 2, width);
          }
          break;
        }
        case "colormatte": {
          const bgColor = (clip.details.color as string) ?? "#000000";
          ctx.fillStyle = bgColor;
          ctx.fillRect(0, 0, width, height);
          break;
        }
      }
    } catch (e) {
      console.warn(`[FrameRenderer] Error drawing clip ${clip.id}:`, e);
    }

    ctx.restore();

    recordRendered(clip.id, frame, {
      drawn: true,
      filter: evaluation.filter || undefined,
      transform: `translate(${transform.x},${transform.y}) scale(${transform.scaleX},${transform.scaleY}) rotate(${transform.rotate}deg) flip(${transform.flipX ? 1 : 0},${transform.flipY ? 1 : 0})`,
      opacity: evaluation.opacity,
    });
  }
}

// ─── Font Loading ───────────────────────────────────────────────────────────

async function loadFontsForExport(fonts: ExportSnapshot["fonts"]): Promise<void> {
  const loadPromises = fonts
    .filter((f) => f.url)
    .map(async (font) => {
      try {
        const response = await fetch(font.url!);
        if (!response.ok) {
          console.warn(`Font fetch failed for ${font.postScriptName}: ${response.status}`);
          return;
        }
        const buffer = await response.arrayBuffer();
        const face = new FontFace(font.postScriptName, buffer);
        await face.load();
        document.fonts.add(face);
      } catch (e) {
        console.warn(`Failed to load font ${font.postScriptName}:`, e);
      }
    });

  await Promise.allSettled(loadPromises);
}

// ─── PngFrameEncoder ────────────────────────────────────────────────────────

export class PngFrameEncoder implements FrameEncoder {
  private frames: Blob[] = [];

  async init(_width: number, _height: number, _fps: number): Promise<void> {
    this.frames = [];
  }

  async encodeFrame(canvas: HTMLCanvasElement): Promise<void> {
    const blob = await new Promise<Blob | null>((resolve) => {
      canvas.toBlob(resolve, "image/png");
    });
    if (blob) {
      this.frames.push(blob);
    }
  }

  async finalize(): Promise<Blob[]> {
    return this.frames;
  }
}

// ─── Main Render Function ───────────────────────────────────────────────────

export async function renderExportFrames(
  snapshot: ExportSnapshot,
  encoder: FrameEncoder,
  onFrame: (frame: number) => void,
  signal?: AbortSignal
): Promise<void> {
  const { fps, width, height, startFrame, endFrame } = snapshot;
  const totalFrames = endFrame - startFrame;

  console.log(`[FrameRenderer] startFrame=${startFrame} endFrame=${endFrame} totalFrames=${totalFrames} fps=${fps}`);
  console.log(`[FrameRenderer] canvas: ${width}x${height}`);

  await encoder.init(width, height, fps);

  const mediaCache = createMediaCache();
  const requests = collectMediaRequests(snapshot);
  console.log(`[FrameRenderer] Pre-loading ${requests.length} media files...`);

  const results = await preloadMedia(requests, mediaCache);
  const failed = results.filter((r) => !r.success);
  if (failed.length > 0) {
    throw new Error(
      `Preload failed for ${failed.length} media item(s): ` +
      failed.map((f) => `${f.request.type}:${f.request.src}`).join(", ")
    );
  }

  validateMedia(requests, mediaCache);

  const captureCanvas = document.createElement("canvas");
  captureCanvas.width = width;
  captureCanvas.height = height;

  const frameTimes: number[] = [];

  for (let frame = startFrame; frame <= endFrame; frame++) {
    if (signal?.aborted) {
      throw new DOMException("Export aborted", "AbortError");
    }

    const frameStart = performance.now();
    const timeMs = (frame / fps) * 1000;

    await captureFrameToCanvas(snapshot, timeMs, mediaCache, captureCanvas);

    const captureMs = performance.now() - frameStart;

    const encodeStart = performance.now();
    await encoder.encodeFrame(captureCanvas);
    const encodeMs = performance.now() - encodeStart;

    const totalTime = performance.now() - frameStart;

    frameTimes.push(totalTime);
    if (frameTimes.length > 30) frameTimes.shift();

    const frameIdx = frame - startFrame;
    if (frameIdx % PROFILE_EVERY_N === 0 || frameIdx === totalFrames - 1 || frameIdx < 3) {
      const avg = frameTimes.reduce((a, b) => a + b, 0) / frameTimes.length;
      const remaining = totalFrames - frameIdx - 1;
      const etaSec = (avg * remaining) / 1000;
      console.log(
        `[FrameRenderer] Frame ${frameIdx + 1}/${totalFrames} ` +
        `Capture:${captureMs.toFixed(1)}ms ` +
        `Encode:${encodeMs.toFixed(1)}ms Total:${totalTime.toFixed(1)}ms ` +
        `Avg:${avg.toFixed(1)}ms ETA:${etaSec.toFixed(0)}s`
      );
    }

    onFrame(frameIdx);
  }

  const avg = frameTimes.reduce((a, b) => a + b, 0) / frameTimes.length;
  console.log(`[FrameRenderer] Done. ${totalFrames} frames, avg ${avg.toFixed(1)}ms/frame`);
}

export { loadFontsForExport };
