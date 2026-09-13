/**
 * local-render.ts
 * -----------------
 * Local pre-render for timeline clips. Plays the clip in an off-
 * screen video element, draws every frame onto a canvas, and
 * records the canvas with MediaRecorder. The result is a flat webm
 * blob URL that replaces the clip details.src and clears applied
 * effects so the player takes the flat fast path on subsequent
 * playback - smooth preview, no per-frame effect cost.
 *
 * For caption clips with no video source, the render bakes the
 * caption text + active keyframe animation into the canvas for the
 * clip duration. After that, scrubbing the caption is a flat-video
 * read (no React re-render of the overlay each frame).
 *
 * The original source URL is preserved on details.originalSrc so
 * the user can Restore Unrendered later.
 */

export interface LocalRenderOptions {
  src?: string;
  width: number;
  height: number;
  fps: number;
  durationMs: number;
  onProgress?: (p: number) => void;
  caption?: {
    text: string;
    color: string;
    fontSize: number;
    fontFamily: string;
    fontWeight: number | string;
    animationName?: string;
    animationDurationMs: number;
    perWordStaggerMs: number;
    background?: string;
  };
}

export interface LocalRenderResult {
  blob: Blob;
  url: string;
  mimeType: string;
}

const pickMime = (): string => {
  const candidates = [
    "video/webm;codecs=vp9",
    "video/webm;codecs=vp8",
    "video/webm",
  ];
  for (const m of candidates) {
    if (typeof MediaRecorder !== "undefined" && MediaRecorder.isTypeSupported(m)) return m;
  }
  return "video/webm";
};

export const renderClipToFlatVideo = (opts: LocalRenderOptions): Promise<LocalRenderResult> => {
  return new Promise<LocalRenderResult>((resolve, reject) => {
    try {
      const canvas = document.createElement("canvas");
      canvas.width = opts.width;
      canvas.height = opts.height;
      const ctx = canvas.getContext("2d");
      if (!ctx) {
        reject(new Error("Canvas 2D context unavailable"));
        return;
      }

      const stream = canvas.captureStream(opts.fps);
      const mimeType = pickMime();
      const recorder = new MediaRecorder(stream, { mimeType, videoBitsPerSecond: 4_000_000 });
      const chunks: Blob[] = [];
      recorder.ondataavailable = (e) => { if (e.data && e.data.size > 0) chunks.push(e.data); };
      recorder.onstop = () => {
        const blob = new Blob(chunks, { type: mimeType });
        const url = URL.createObjectURL(blob);
        resolve({ blob, url, mimeType });
      };
      recorder.onerror = (e: any) => reject(new Error(e?.error?.message ?? "MediaRecorder error"));

      if (opts.caption) {
        const c = opts.caption;
        const words = c.text.split(/\s+/).filter(Boolean);
        const startWall = performance.now();
        const drawFrame = () => {
          const elapsed = performance.now() - startWall;
          const t = elapsed;
          ctx!.fillStyle = c.background ?? "#000000";
          ctx!.fillRect(0, 0, opts.width, opts.height);
          ctx!.font = `${c.fontWeight} ${c.fontSize}px ${c.fontFamily}, sans-serif`;
          ctx!.textBaseline = "middle";
          ctx!.textAlign = "left";
          const widths = words.map((w) => ctx!.measureText(w).width);
          const gap = 6;
          const total = widths.reduce((a, b) => a + b + gap, -gap);
          let cursor = (opts.width - total) / 2;
          const y = opts.height / 2;
          words.forEach((w, i) => {
            const wordStart = i * c.perWordStaggerMs;
            const wordDur = c.animationDurationMs;
            const p = Math.max(0, Math.min(1, (t - wordStart) / wordDur));
            ctx!.save();
            let opacity = p;
            let ty = 0;
            let tx = 0;
            let scale = 0.6 + 0.4 * p;
            if (c.animationName === "anim-slide-bottom") {
              opacity = p;
              ty = (1 - p) * 40;
              scale = 1;
            } else if (c.animationName === "anim-slide-top") {
              opacity = p;
              ty = (1 - p) * -40;
              scale = 1;
            } else if (c.animationName === "anim-slide-left" || c.animationName === "anim-slide-right") {
              opacity = p;
              tx = (1 - p) * (c.animationName === "anim-slide-left" ? -60 : 60);
              scale = 1;
            } else if (c.animationName === "anim-pop-bounce") {
              const k = p;
              if (k < 0.6) scale = 0.3 + (1.1 - 0.3) * (k / 0.6);
              else if (k < 0.8) scale = 1.1 + (0.95 - 1.1) * ((k - 0.6) / 0.2);
              else scale = 0.95 + (1 - 0.95) * ((k - 0.8) / 0.2);
              opacity = k;
            } else if (c.animationName === "anim-pop") {
              scale = 0 + 1 * p;
              opacity = p;
            } else if (c.animationName === "anim-rotate") {
              opacity = p;
              scale = 0.6 + 0.4 * p;
            } else if (c.animationName === "anim-flip") {
              opacity = p;
              scale = 1;
            }
            ctx!.globalAlpha = opacity;
            const cx = cursor + widths[i] / 2;
            ctx!.translate(cx, y + ty);
            ctx!.scale(scale, scale);
            ctx!.fillStyle = c.color;
            ctx!.textAlign = "center";
            ctx!.fillText(w, 0, 0);
            ctx!.restore();
            cursor += widths[i] + gap;
          });
          if (opts.onProgress) opts.onProgress(Math.min(1, t / opts.durationMs));
          if (elapsed < opts.durationMs) requestAnimationFrame(drawFrame);
        };
        recorder.start(100);
        requestAnimationFrame(drawFrame);
        setTimeout(() => recorder.stop(), opts.durationMs + 80);
        return;
      }

      if (!opts.src) {
        reject(new Error("No src provided for video render"));
        return;
      }
      const video = document.createElement("video");
      video.src = opts.src;
      video.crossOrigin = "anonymous";
      video.muted = true;
      video.preload = "auto";
      video.playsInline = true;
      const totalSec = opts.durationMs / 1000;
      const startWall = performance.now();
      let cancelled = false;

      const drawLoop = () => {
        if (cancelled) return;
        ctx!.drawImage(video, 0, 0, opts.width, opts.height);
        const elapsed = (performance.now() - startWall) / 1000;
        if (opts.onProgress) opts.onProgress(Math.min(1, elapsed / totalSec));
        if (elapsed < totalSec) requestAnimationFrame(drawLoop);
        else recorder.stop();
      };

      video.onloadedmetadata = () => {
        recorder.start(100);
        video.currentTime = 0;
        video.play().then(() => requestAnimationFrame(drawLoop)).catch((err) => {
          cancelled = true;
          reject(err);
        });
      };
      video.onerror = () => {
        cancelled = true;
        reject(new Error("Failed to load source video"));
      };
    } catch (e) {
      reject(e);
    }
  });
};

export const revokeLocalRenderUrl = (url?: string) => {
  if (url && url.startsWith("blob:")) URL.revokeObjectURL(url);
};
