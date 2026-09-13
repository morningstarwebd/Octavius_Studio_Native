"use client";

/**
 * preview-cache/segment-render.tsx
 *
 * V2: bake a single timeline segment into a webm at full quality.
 *
 * The render mounts the live `<Composition>` into a hidden offscreen
 * container, drives the bake playhead through `BakePlayheadProvider`
 * (so the live editor's engine playhead is never touched), and captures
 * each frame to a sibling capture canvas via `MediaRecorder`.
 *
 * One segment is rendered at a time. The serial host in
 * `segment-bake-host.ts` iterates over the segment plan.
 */

import React, { useCallback, useEffect, useRef } from "react";
import { createRoot, type Root } from "react-dom/client";
import { nanoid } from "nanoid";
import { Player as RemotionPlayer, type PlayerRef } from "@remotion/player";

import Composition from "../../player/composition";
import { engineStore } from "../../engine/engine-core";
import { EngineProvider } from "../../engine/engine-provider";
import { PanelVisibilityProvider } from "../../panel-visibility-context";
import { MaskDrawingProvider } from "../../panels/mask-drawing-context";
import { HSLEyedropperProvider } from "../../panels/hsl-eyedropper-context";
import {
  BakePlayheadProvider,
  useBakePlayhead,
  useSetBakePlayhead,
} from "./bake-playhead-context";
import { hashSegment } from "./hash";
import { previewCache } from "./manager";
import type { PreviewCacheCodec, SegmentCacheEntry } from "./types";
import { dbg } from "../../utils/debug-logger";

export interface SegmentRenderOptions {
  startMs: number;
  endMs: number;
  boundaryReason: SegmentCacheEntry["boundaryReason"];
  signal?: AbortSignal;
  onProgress?: (info: { frame: number; totalFrames: number; fraction: number }) => void;
}

function pickMime(): PreviewCacheCodec {
  if (typeof MediaRecorder === "undefined") return "video/webm";
  const candidates: PreviewCacheCodec[] = [
    "video/webm;codecs=vp9",
    "video/webm;codecs=vp8",
    "video/webm",
  ];
  for (const m of candidates) {
    if (MediaRecorder.isTypeSupported(m)) return m;
  }
  return "video/webm";
}

const waitTwoFrames = () =>
  new Promise<void>((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  });

/**
 * Sleep until the wall clock reaches 	argetMs (measured against
 * performance.now()).  If we are already past the target, resolves
 * immediately.  This is what paces the bake loop at exactly the
 * target frame rate so the output webm's duration matches the
 * timeline duration.  Without this, a slow loop (heavy effect)
 * produces a webm that is longer than expected, which then plays
 * back as slow-motion.
 */
const waitUntil = (targetMs: number): Promise<void> =>
  new Promise<void>((resolve) => {
    const now = performance.now();
    const delay = targetMs - now;
    if (delay <= 0) {
      resolve();
      return;
    }
    setTimeout(resolve, delay);
  });

const SegmentInner: React.FC<{
  width: number;
  height: number;
  fps: number;
  startMs: number;
  endMs: number;
  captureCanvasRef: React.RefObject<HTMLCanvasElement | null>;
  containerRef: React.RefObject<HTMLDivElement | null>;
  ctrl: AbortController;
  onProgress: SegmentRenderOptions["onProgress"];
}> = ({ width, height, fps, startMs, endMs, captureCanvasRef, containerRef, ctrl, onProgress }) => {
  const setMs = useSetBakePlayhead();
  useBakePlayhead();
  const playerRef = useRef<PlayerRef>(null);

  const durationInFrames = Math.max(1, Math.round(((endMs - startMs) / 1000) * fps));

  const seekAndSetMs = useCallback((ms: number) => {
    setMs(ms);
    const frame = Math.round(((ms - startMs) / 1000) * fps);
    try { playerRef.current?.seekTo(Math.max(0, Math.min(frame, durationInFrames - 1))); } catch { /* ignore */ }
  }, [setMs, startMs, fps, durationInFrames]);

  useEffect(() => {
    let cancelled = false;
    const totalFrames = durationInFrames;

    const run = async () => {
      for (let i = 0; i < 60 && !cancelled; i++) {
        if (containerRef.current && captureCanvasRef.current) break;
        await new Promise((r) => requestAnimationFrame(r));
      }
      if (cancelled) return;
      const container = containerRef.current;
      const captureCanvas = captureCanvasRef.current;
      if (!container || !captureCanvas) return;
      const ctx = captureCanvas.getContext("2d");
      if (!ctx) return;

      captureCanvas.width = width;
      captureCanvas.height = height;

      // captureStream(0) means 'manual frame mode' -- we drive the
      // recorder's frame clock ourselves by calling track.requestFrame()
      // immediately after each draw.  This is the only way to make
      // the output webm's duration match (endMs - startMs) exactly,
      // regardless of how slow the loop is.  captureStream(fps) ties
      // capture to the canvas's rAF cadence, which is decoupled from
      // our draw loop and produces a webm that is LONGER than the
      // timeline when the loop is slow (heavy effects) -- that is the
      // 'stretched / slow-motion' preview the user saw.
      const stream = (captureCanvas as any).captureStream(0) as MediaStream;
      const mimeType = pickMime();
      const recorder = new MediaRecorder(stream, {
        mimeType,
        videoBitsPerSecond: 4_000_000,
      });
      // The first video track is what we drive via requestFrame().
      const videoTrack = stream.getVideoTracks()[0] as
        | (MediaStreamTrack & { requestFrame?: () => void })
        | undefined;
      const chunks: Blob[] = [];
      recorder.ondataavailable = (e) => {
        if (e.data && e.data.size > 0) chunks.push(e.data);
      };
      const stopped = new Promise<Blob>((resolve, reject) => {
        recorder.onstop = () => resolve(new Blob(chunks, { type: mimeType }));
        recorder.onerror = (ev: any) =>
          reject(new Error(ev?.error?.message ?? "MediaRecorder error"));
      });
      const onAbort = () => { try { recorder.stop(); } catch { /* ignore */ } };
      ctrl.signal.addEventListener("abort", onAbort);

      recorder.start(100);

      dbg("bake", `SegmentInner: bake loop STARTING`, {
        totalFrames,
        fps,
        startMs,
        endMs,
        width,
        height,
      });

      // Pace the bake loop at exactly fps Hz in wall-clock time so the
      // output webm's duration matches the timeline duration.  Without
      // this, a slow render (e.g. heavy extract effect) makes the webm
      // longer than expected, which then plays back as slow-motion.
      const bakeStart = performance.now();
      try {
        for (let frame = 0; frame < totalFrames; frame++) {
          if (cancelled || ctrl.signal.aborted) break;
          const ms = startMs + (frame * 1000) / fps;
          // Target wall-clock time for this frame's seek.
          const frameStart = bakeStart + (frame * 1000) / fps;
          // If we are ahead of the target, wait.  If we are behind
          // (the render is slower than fps), skip the wait and draw
          // immediately so the recorder keeps recording in real time.
          if (performance.now() < frameStart) {
            await waitUntil(frameStart);
          }
          seekAndSetMs(ms);
          // Wait one frame for the Remotion Player to render the
          // seeked frame.  Do NOT pace the wait on fps; we just need
          // the player to have produced a frame.
          await waitTwoFrames();
          drawContainerToCapture(container, captureCanvas, ctx, width, height);
          // Hand the freshly drawn frame to the recorder.  This is
          // what makes the webm exactly (totalFrames / fps) seconds
          // long regardless of how slow the loop ran.
          if (videoTrack?.requestFrame) videoTrack.requestFrame();

          if (frame % 30 === 0 || frame === totalFrames - 1) {
            dbg("bake", `SegmentInner: FRAME`, {
              frame: frame + 1,
              totalFrames,
              timeMs: ms.toFixed(1),
              fraction: ((frame + 1) / totalFrames * 100).toFixed(1) + "%",
            });
          }

          onProgress?.({ frame: frame + 1, totalFrames, fraction: (frame + 1) / totalFrames });
        }
      } finally {
        try { recorder.stop(); } catch { /* ignore */ }
        ctrl.signal.removeEventListener("abort", onAbort);
      }
      const blob = await stopped.catch(() => new Blob([], { type: mimeType }));

      dbg("bake", `SegmentInner: bake loop DONE`, {
        blobSize: blob.size,
        mimeType,
        totalFrames,
      });

      if (cancelled || ctrl.signal.aborted) return;
      window.dispatchEvent(
        new CustomEvent("preview-cache:segment-blob-ready", { detail: { blob, mimeType } }),
      );
    };

    void run();
    return () => {
      cancelled = true;
    };
  }, [width, height, fps, startMs, endMs, captureCanvasRef, containerRef, ctrl, onProgress, seekAndSetMs, durationInFrames]);

  return (
    <RemotionPlayer
      ref={playerRef}
      component={Composition as any}
      durationInFrames={durationInFrames}
      compositionWidth={width}
      compositionHeight={height}
      fps={fps}
      autoPlay={false}
      acknowledgeRemotionLicense
      style={{ width, height }}
    />
  );
};

function drawContainerToCapture(
  container: HTMLDivElement,
  _capture: HTMLCanvasElement,
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
): void {
  ctx.clearRect(0, 0, width, height);
  const canvases = container.querySelectorAll("canvas");
  if (canvases.length > 0) {
    for (const c of Array.from(canvases)) {
      try { ctx.drawImage(c as HTMLCanvasElement, 0, 0, width, height); } catch { /* ignore */ }
    }
    return;
  }
  const videos = container.querySelectorAll("video");
  for (const v of Array.from(videos)) {
    try { ctx.drawImage(v as HTMLVideoElement, 0, 0, width, height); } catch { /* ignore */ }
  }
}

/**
 * Render one segment. Returns the `SegmentCacheEntry` after writing the
 * webm to IndexedDB.
 */
export function renderSegment(opts: SegmentRenderOptions): Promise<SegmentCacheEntry> {
  const state = engineStore.getState();
  const seq = state.sequences?.[state.rootSequenceId];
  const width = seq?.canvas?.width ?? 1280;
  const height = seq?.canvas?.height ?? 720;
  const fps = seq?.fps ?? 30;
  const totalFrames = Math.max(1, Math.round(((opts.endMs - opts.startMs) / 1000) * fps));

  dbg("bake", `renderSegment: START (slow path)`, {
    startMs: opts.startMs,
    endMs: opts.endMs,
    durationMs: opts.endMs - opts.startMs,
    width,
    height,
    fps,
    totalFrames,
    boundaryReason: opts.boundaryReason,
  });

  const ctrl = new AbortController();
  if (opts.signal) {
    if (opts.signal.aborted) {
      return Promise.reject(new DOMException("aborted", "AbortError"));
    }
    opts.signal.addEventListener("abort", () => ctrl.abort());
  }

  const blobPromise = new Promise<Blob>((resolve, reject) => {
    const onReady = (e: Event) => {
      const ce = e as CustomEvent<{ blob: Blob; mimeType: string }>;
      window.removeEventListener("preview-cache:segment-blob-ready", onReady as EventListener);
      resolve(ce.detail.blob);
    };
    const onAbort = () => {
      window.removeEventListener("preview-cache:segment-blob-ready", onReady as EventListener);
      reject(new DOMException("render aborted", "AbortError"));
    };
    window.addEventListener("preview-cache:segment-blob-ready", onReady as EventListener);
    ctrl.signal.addEventListener("abort", onAbort);
  });

  const host = document.createElement("div");
  host.setAttribute("data-preview-segment-host", `${opts.startMs}-${opts.endMs}`);
  host.style.position = "fixed";
  host.style.left = "-10000px";
  host.style.top = "0";
  host.style.width = `${width}px`;
  host.style.height = `${height}px`;
  host.style.pointerEvents = "none";
  host.style.zIndex = "-1";
  document.body.appendChild(host);

  let root: Root | null = null;
  const cleanup = () => {
    try { root?.unmount(); } catch { /* ignore */ }
    if (host.parentNode) host.parentNode.removeChild(host);
  };

  return new Promise<SegmentCacheEntry>(async (resolve, reject) => {
    try {
      root = createRoot(host);
      root.render(
        <EngineProvider>
          <PanelVisibilityProvider>
            <MaskDrawingProvider>
              <HSLEyedropperProvider>
                <BakePlayheadProvider initialMs={opts.startMs}>
                  <SegmentShell
                    width={width}
                    height={height}
                    fps={fps}
                    startMs={opts.startMs}
                    endMs={opts.endMs}
                    ctrl={ctrl}
                    onProgress={opts.onProgress}
                  />
                </BakePlayheadProvider>
              </HSLEyedropperProvider>
            </MaskDrawingProvider>
          </PanelVisibilityProvider>
        </EngineProvider>,
      );

      const blob = await blobPromise.finally(cleanup);
      if (ctrl.signal.aborted) {
        reject(new DOMException("render aborted", "AbortError"));
        return;
      }

      const hashes = hashSegment(state, opts.startMs, opts.endMs, { width, height }, fps);
      const id = nanoid();
      const blobKey = `segment-${id}`;
      const entry = await previewCache.setSegment(
        {
          id,
          kind: "segment",
          rootSequenceId: state.rootSequenceId,
          blobKey,
          codec: pickMime(),
          width,
          height,
          fps,
          compositionHash: hashes.compositionHash,
          startMs: opts.startMs,
          endMs: opts.endMs,
          boundaryReason: opts.boundaryReason,
          clipIds: hashes.clipIds,
          transitionIds: hashes.transitionIds,
        },
        blob,
      );
      resolve(entry);
    } catch (e) {
      cleanup();
      reject(e);
    }
  });
}

const SegmentShell: React.FC<{
  width: number;
  height: number;
  fps: number;
  startMs: number;
  endMs: number;
  ctrl: AbortController;
  onProgress: SegmentRenderOptions["onProgress"];
}> = ({ width, height, fps, startMs, endMs, ctrl, onProgress }) => {
  const captureCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);
  return (
    <div
      style={{
        position: "fixed",
        left: -10000,
        top: 0,
        width,
        height,
        opacity: 0,
        pointerEvents: "none",
      }}
    >
      <div
        ref={containerRef}
        data-bake-target="true"
        style={{ position: "absolute", inset: 0, width, height }}
      >
        <SegmentInner
          width={width}
          height={height}
          fps={fps}
          startMs={startMs}
          endMs={endMs}
          captureCanvasRef={captureCanvasRef}
          containerRef={containerRef}
          ctrl={ctrl}
          onProgress={onProgress}
        />
      </div>
      <canvas
        ref={captureCanvasRef}
        width={width}
        height={height}
        style={{ position: "absolute", inset: 0, opacity: 0, pointerEvents: "none" }}
      />
    </div>
  );
};
