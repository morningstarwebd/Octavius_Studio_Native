"use client";

/**
 * preview-cache/clip-render.tsx
 *
 * V1 non-destructive clip preview render.
 *
 * Mounts the live `<Composition>` into a hidden offscreen container,
 * drives the bake playhead through `BakePlayheadProvider` (so the live
 * editor's engine playhead is never touched), and captures each frame
 * to a sibling capture canvas via `MediaRecorder`.
 *
 * The clip's effect graph is NEVER modified: this function reads it from
 * `engineStore.getState()`, captures the result, and writes the entry to
 * IndexedDB. The player then reads the entry and substitutes a `<video>`
 * fast path on subsequent playback.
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
import { hashClip } from "./hash";
import { previewCache } from "./manager";
import type { ClipCacheEntry, PreviewCacheCodec } from "./types";

export interface ClipPreviewRenderOptions {
  clipId: string;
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
 * Inner React subtree. Reads the bake playhead (so React commits a
 * consistent frame for the given ms) and bridges it back to a side-effect
 * that captures the DOM.
 */
const BakeInner: React.FC<{
  width: number;
  height: number;
  fps: number;
  startMs: number;
  endMs: number;
  captureCanvasRef: React.RefObject<HTMLCanvasElement | null>;
  containerRef: React.RefObject<HTMLDivElement | null>;
  ctrl: AbortController;
  onProgress: ClipPreviewRenderOptions["onProgress"];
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
      // Wait for container + capture canvas to be present.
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

      const stream = captureCanvas.captureStream(fps);
      const mimeType = pickMime();
      const recorder = new MediaRecorder(stream, {
        mimeType,
        videoBitsPerSecond: 6_000_000,
      });
      const chunks: Blob[] = [];
      recorder.ondataavailable = (e) => {
        if (e.data && e.data.size > 0) chunks.push(e.data);
      };
      const stopped = new Promise<Blob>((resolve, reject) => {
        recorder.onstop = () => resolve(new Blob(chunks, { type: mimeType }));
        recorder.onerror = (ev: any) =>
          reject(new Error(ev?.error?.message ?? "MediaRecorder error"));
      });
      const onAbort = () => {
        try { recorder.stop(); } catch { /* ignore */ }
      };
      ctrl.signal.addEventListener("abort", onAbort);

      recorder.start(100);

      try {
        for (let frame = 0; frame < totalFrames; frame++) {
          if (cancelled || ctrl.signal.aborted) break;
          const ms = startMs + (frame * 1000) / fps;
          seekAndSetMs(ms);
          await waitTwoFrames();
          drawContainerToCapture(container, captureCanvas, ctx, width, height);
          onProgress?.({ frame: frame + 1, totalFrames, fraction: (frame + 1) / totalFrames });
        }
      } finally {
        try { recorder.stop(); } catch { /* ignore */ }
        ctrl.signal.removeEventListener("abort", onAbort);
      }
      const blob = await stopped.catch(() => new Blob([], { type: mimeType }));
      if (cancelled || ctrl.signal.aborted) return;
      window.dispatchEvent(
        new CustomEvent("preview-cache:clip-blob-ready", { detail: { blob, mimeType } }),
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

/**
 * Draws the offscreen container onto the capture canvas. We use
 * `drawImage` on any inner `<video>` and `<canvas>` elements the live
 * composition produced; this is the same data the user sees on screen.
 */
function drawContainerToCapture(
  container: HTMLDivElement,
  _capture: HTMLCanvasElement,
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
): void {
  ctx.clearRect(0, 0, width, height);
  // Prefer canvas elements (the GPU pipeline writes here).
  const canvases = container.querySelectorAll("canvas");
  if (canvases.length > 0) {
    for (const c of Array.from(canvases)) {
      try { ctx.drawImage(c as HTMLCanvasElement, 0, 0, width, height); } catch { /* ignore */ }
    }
    return;
  }
  // Fall back to video elements.
  const videos = container.querySelectorAll("video");
  for (const v of Array.from(videos)) {
    try { ctx.drawImage(v as HTMLVideoElement, 0, 0, width, height); } catch { /* ignore */ }
  }
}

/**
 * Top-level orchestrator. Mounts the hidden bake subtree into a fixed
 * offscreen container, drives the bake, and returns the resulting
 * `ClipCacheEntry` after writing the webm to IndexedDB.
 */
export function renderClipPreview(opts: ClipPreviewRenderOptions): Promise<ClipCacheEntry> {
  const state = engineStore.getState();
  const clip = state.clips[opts.clipId];
  if (!clip) return Promise.reject(new Error(`clip not found: ${opts.clipId}`));
  const seq = state.sequences?.[state.rootSequenceId];
  const width = seq?.canvas?.width ?? 1280;
  const height = seq?.canvas?.height ?? 720;
  const fps = seq?.fps ?? 30;
  const startMs = clip.display.from;
  const endMs = clip.display.to;
  if (endMs <= startMs) return Promise.reject(new Error("clip has zero duration"));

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
      window.removeEventListener("preview-cache:clip-blob-ready", onReady as EventListener);
      resolve(ce.detail.blob);
    };
    const onAbort = () => {
      window.removeEventListener("preview-cache:clip-blob-ready", onReady as EventListener);
      reject(new DOMException("render aborted", "AbortError"));
    };
    window.addEventListener("preview-cache:clip-blob-ready", onReady as EventListener);
    ctrl.signal.addEventListener("abort", onAbort);
  });

  const host = document.createElement("div");
  host.setAttribute("data-preview-bake-host", opts.clipId);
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

  return new Promise<ClipCacheEntry>(async (resolve, reject) => {
    try {
      root = createRoot(host);
      root.render(
        <EngineProvider>
          <PanelVisibilityProvider>
            <MaskDrawingProvider>
              <HSLEyedropperProvider>
                <BakePlayheadProvider initialMs={startMs}>
                  <BakeShell
                    width={width}
                    height={height}
                    fps={fps}
                    startMs={startMs}
                    endMs={endMs}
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

      // Keyframes are part of the cache identity: omitting them let a bake made
      // with the OLD animated values stay "fresh" after a keyframe edit.
      const hashes = hashClip(clip, state.globalGrading, state.keyframesByClip);
      const id = nanoid();
      const blobKey = `clip-${id}`;
      const entry = await previewCache.setClip(
        {
          id,
          kind: "clip",
          rootSequenceId: state.rootSequenceId,
          blobKey,
          codec: pickMime(),
          width,
          height,
          fps,
          compositionHash: `${hashes.effectHash}:${hashes.gradingHash}:${hashes.rotoscopeVersion}`,
          clipId: opts.clipId,
          startMs,
          endMs,
          effectHash: hashes.effectHash,
          gradingHash: hashes.gradingHash,
          rotoscopeVersion: hashes.rotoscopeVersion,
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

/**
 * Hidden offscreen shell: provides refs to the inner capture canvas and
 * the composition container, and renders the live `<Composition />`.
 */
const BakeShell: React.FC<{
  width: number;
  height: number;
  fps: number;
  startMs: number;
  endMs: number;
  ctrl: AbortController;
  onProgress: ClipPreviewRenderOptions["onProgress"];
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
        <BakeInner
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
