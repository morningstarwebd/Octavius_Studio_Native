/**
 * reproducer-capture.ts — Capture reproducible parity test data from live editor state
 *
 * Exposes window.__reproducer API for:
 *   1. Mark current frame (store DIAG_TARGET_FRAME + DIAG_TARGET_TIME_MS)
 *   2. Auto-detect clips with Extract effect
 *   3. Capture full project snapshot in Native Export format
 *   4. Download reproducer bundle as reproducer.json
 *
 * Usage in browser console:
 *   window.__reproducer.markFrame()
 *   window.__reproducer.capture()
 *
 * Or append ?diag=1 to URL and use keyboard:
 *   F9 = mark frame
 *   F10 = capture reproducer
 */

import { engineStore } from "../../engine/engine-core";
import type { ExportSnapshot } from "../export/types";
import { encodeTransitionParams } from "../../transitions/params";
import { getTransitionDef } from "../../data/video-transitions";

// ─── Types ────────────────────────────────────────────────────────────────────

export interface MarkedFrame {
  timelineFrame: number;
  timelineTimeMs: number;
  compositionFps: number;
  compositionWidth: number;
  compositionHeight: number;
  clipsWithExtract: ExtractClipInfo[];
  videoElementCurrentTime?: number;
  markedAt: number;
}

export interface ExtractClipInfo {
  clipId: string;
  name: string;
  trackId: string;
  mediaSrc: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  playbackRate: number;
  extractParams: Record<string, unknown>;
  extractEnabled: boolean;
}

export interface ReproducerBundle {
  type: "parity-reproducer";
  schemaVersion: 1;
  marker: MarkedFrame;
  metadata: {
    capturedAt: string;
    projectId: string;
    projectName: string;
    extractClipId: string;
    mediaPath: string;
    nativeExportSnapshot: unknown;
  };
}

// ─── State ────────────────────────────────────────────────────────────────────

let _diagFrame: number | null = null;
let _diagTimeMs: number | null = null;

// ─── Helpers ──────────────────────────────────────────────────────────────────

function detectFileTypeFromHeader(bytes: Uint8Array): string | null {
  if (bytes.length >= 4) {
    const view = new DataView(bytes.buffer);
    if (view.getUint32(0) === 0x1a45dfa3) return "mkv/webm";
    if (bytes[0] === 0x00 && bytes[1] === 0x00 && bytes[2] === 0x00 && bytes[3] === 0x1c) return "mp4";
    if (bytes[0] === 0x66 && bytes[1] === 0x74 && bytes[2] === 0x79 && bytes[3] === 0x70) return "mp4";
    if (bytes[0] === 0x89 && bytes[1] === 0x50) return "png";
    if (bytes[0] === 0xff && bytes[1] === 0xd8) return "jpg";
  }
  if (bytes.length >= 8) {
    const riff = new TextDecoder().decode(bytes.slice(0, 4));
    if (riff === "RIFF") {
      const webp = new TextDecoder().decode(bytes.slice(8, 12));
      if (webp === "WEBP") return "webp";
    }
  }
  return null;
}

function formatTimestamp(): string {
  const d = new Date();
  return d.toISOString().replace(/[:.]/g, "-");
}

// ─── Clip conversion (camelCase → snake_case, matching native-export-adapter) ─

function convertClipToRust(c: Record<string, unknown>, canvasWidth: number, canvasHeight: number): Record<string, unknown> {
  // v4 transform contract: transform.x/y is the media box TOP-LEFT on the
  // canvas. Pass the browser's top-left coordinates through unchanged (no
  // +halfW/+halfH), matching native-export-adapter.
  const t = c.transform as Record<string, unknown> | undefined;
  // Text/Caption Render Contract (Phase 1 — snapshot completeness): guarantee
  // explicit boxPaddingX/Y for boxed text/caption clips (see native-export-adapter).
  const sourceDetails = (c.details as Record<string, unknown> | undefined) ?? {};
  const ctype = (c.type as string | undefined) ?? "";
  const isTextLike = ctype === "text" || ctype === "caption";
  const boxOn =
    sourceDetails.boxBackgroundEnabled === true ||
    (typeof sourceDetails.boxColor === "string" &&
      sourceDetails.boxColor.trim() !== "" &&
      sourceDetails.boxColor.trim() !== "transparent");
  const details: Record<string, unknown> = { ...sourceDetails };
  if (isTextLike && boxOn) {
    if (details.boxPaddingX === undefined || details.boxPaddingX === null) details.boxPaddingX = 16;
    if (details.boxPaddingY === undefined || details.boxPaddingY === null) details.boxPaddingY = 8;
  }
  return {
    id: c.id,
    type: c.type,
    track_id: c.trackId ?? "",
    name: c.name ?? "",
    display: c.display ?? { from: 0, to: 0 },
    trim: c.trim ?? { from: 0, to: 0 },
    transform: {
      x: (t?.x as number) ?? 0,
      y: (t?.y as number) ?? 0,
      scale_x: t?.scaleX ?? 1,
      scale_y: t?.scaleY ?? 1,
      rotate: t?.rotate ?? 0,
      opacity: t?.opacity ?? 1,
      flip_x: t?.flipX ?? false,
      flip_y: t?.flipY ?? false,
      anchor_x: t?.anchorX ?? 0.5,
      anchor_y: t?.anchorY ?? 0.5,
    },
    details,
    applied_effects: c.appliedEffects ?? [],
    keyframe_ids: c.keyframeIds ?? [],
    source_fps: c.sourceFps ?? null,
    source_duration: c.sourceDuration ?? null,
    is_merged: c.isMerged ?? null,
    merged_clip_data: (c.mergedClipData as Array<Record<string, unknown>> | null)?.map(
      (child) => convertClipToRust(child, canvasWidth, canvasHeight)
    ) ?? null,
  };
}

function convertSnapshotToRust(snapshot: ExportSnapshot): Record<string, unknown> {
  return {
    version: snapshot.version,
    evaluator_version: snapshot.evaluatorVersion,
    scene_revision: snapshot.sceneRevision,
    id: snapshot.id,
    name: snapshot.name,
    fps: snapshot.fps,
    width: snapshot.width,
    height: snapshot.height,
    duration_ms: snapshot.durationMs,
    start_frame: snapshot.startFrame,
    end_frame: snapshot.endFrame,
    total_frames: snapshot.totalFrames,
    background: snapshot.background,
    tracks: snapshot.tracks.map((t) => ({
      id: t.id,
      type: t.type,
      group: t.group,
      name: t.name,
      order: t.order,
      locked: t.locked,
      muted: t.muted,
      hidden: t.hidden,
      clip_ids: t.clipIds,
    })),
    clips: snapshot.clips.map((c) => convertClipToRust(c as unknown as Record<string, unknown>, snapshot.width, snapshot.height)),
    transitions: snapshot.transitions.map((t) => ({
      id: t.id,
      kind: t.kind,
      family: t.family,
      shader: t.shader,
      outgoing_clip_id: t.outgoingClipId,
      incoming_clip_id: t.incomingClipId,
      duration_ms: t.durationMs,
      alignment: t.alignment,
      easing: t.easing,
      // Rust's params map is numeric-only: send the encoded uniform bag.
      params: encodeTransitionParams(getTransitionDef(t.kind), t.params),
      resolved_controls: t.resolvedControls,
      reverse: t.reverse,
    })),
    keyframes_by_clip: snapshot.keyframesByClip,
    fonts: snapshot.fonts,
    global_grading: snapshot.globalGrading,
  };
}

// ─── Auto-detect Extract clips from engine state ──────────────────────────────

function findExtractClips(): ExtractClipInfo[] {
  const state = engineStore.getState();
  const rootSeq = state.sequences[state.rootSequenceId];
  const fps = rootSeq?.fps ?? 30;

  const results: ExtractClipInfo[] = [];

  for (const clip of Object.values(state.clips)) {
    for (const effect of clip.appliedEffects) {
      if (effect.kind === "extract" && effect.enabled) {
        const src = typeof clip.details?.src === "string" ? clip.details.src : "(unknown)";
        results.push({
          clipId: clip.id,
          name: clip.name ?? "(unnamed)",
          trackId: clip.trackId,
          mediaSrc: src,
          display: { from: clip.display.from, to: clip.display.to },
          trim: { from: clip.trim.from, to: clip.trim.to },
          playbackRate: (clip.details?.playbackRate as number) ?? 1,
          extractParams: { ...effect.params },
          extractEnabled: effect.enabled,
        });
      }
    }
  }

  return results;
}

// ─── Mark current frame ──────────────────────────────────────────────────────

export function markCurrentFrame(): MarkedFrame {
  const state = engineStore.getState();
  const rootSeq = state.sequences[state.rootSequenceId];
  const fps = rootSeq?.fps ?? 30;
  const { width, height } = rootSeq?.canvas ?? { width: 1080, height: 1920 };

  const timelineTimeMs = state.ui?.playheadTime ?? 0;
  const timelineFrame = Math.round((timelineTimeMs / 1000) * fps);

  const extractClips = findExtractClips();
  const videoEl = document.querySelector("video") as HTMLVideoElement | null;

  const marker: MarkedFrame = {
    timelineFrame,
    timelineTimeMs,
    compositionFps: fps,
    compositionWidth: width,
    compositionHeight: height,
    clipsWithExtract: extractClips,
    videoElementCurrentTime: videoEl ? (videoEl.currentTime * 1000) : undefined,
    markedAt: Date.now(),
  };

  _diagFrame = timelineFrame;
  _diagTimeMs = timelineTimeMs;

  console.log("[Reproducer] MARKED FRAME:", JSON.stringify(marker, null, 2));
  return marker;
}

// ─── Capture reproducer bundle ────────────────────────────────────────────────

export async function captureReproducer(): Promise<ReproducerBundle> {
  if (_diagFrame === null || _diagTimeMs === null) {
    console.warn("[Reproducer] No frame marked — marking current frame now");
    markCurrentFrame();
  }

  const marker: MarkedFrame = {
    timelineFrame: _diagFrame!,
    timelineTimeMs: _diagTimeMs!,
    compositionFps: (() => {
      const state = engineStore.getState();
      const rootSeq = state.sequences[state.rootSequenceId];
      return rootSeq?.fps ?? 30;
    })(),
    compositionWidth: (() => {
      const state = engineStore.getState();
      const rootSeq = state.sequences[state.rootSequenceId];
      return rootSeq?.canvas?.width ?? 1080;
    })(),
    compositionHeight: (() => {
      const state = engineStore.getState();
      const rootSeq = state.sequences[state.rootSequenceId];
      return rootSeq?.canvas?.height ?? 1920;
    })(),
    clipsWithExtract: findExtractClips(),
    videoElementCurrentTime: (() => {
      const el = document.querySelector("video") as HTMLVideoElement | null;
      return el ? el.currentTime * 1000 : undefined;
    })(),
    markedAt: Date.now(),
  };

  // Build native-format export snapshot
  const { createExportSnapshot } = await import("../export/snapshot");
  const snapshot = createExportSnapshot();

  // Override startFrame/endFrame to single target frame
  snapshot.startFrame = marker.timelineFrame;
  snapshot.endFrame = marker.timelineFrame;
  snapshot.totalFrames = 1;

  const rustSnapshot = convertSnapshotToRust(snapshot);

  const extractClip = marker.clipsWithExtract[0];
  const mediaPath = extractClip?.mediaSrc ?? "(none)";

  const bundle: ReproducerBundle = {
    type: "parity-reproducer",
    schemaVersion: 1,
    marker,
    metadata: {
      capturedAt: formatTimestamp(),
      projectId: snapshot.id,
      projectName: snapshot.name,
      extractClipId: extractClip?.clipId ?? "(none)",
      mediaPath,
      nativeExportSnapshot: rustSnapshot,
    },
  };

  return bundle;
}

// ─── Download helper ──────────────────────────────────────────────────────────

export function downloadReproducerBundle(bundle: ReproducerBundle): void {
  const json = JSON.stringify(bundle, null, 2);
  const blob = new Blob([json], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `reproducer_${bundle.metadata.capturedAt}.json`;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
  console.log("[Reproducer] Downloaded:", a.download);
}

// ─── Combined action (mark + capture + download) ─────────────────────────────

export async function captureAndDownload(): Promise<void> {
  const bundle = await captureReproducer();
  downloadReproducerBundle(bundle);
  console.log("[Reproducer] CAPTURE COMPLETE");
  console.log("[Reproducer] Extract clips found:", bundle.marker.clipsWithExtract.length);
  for (const clip of bundle.marker.clipsWithExtract) {
    console.log(`[Reproducer]   Clip ${clip.clipId}: src=${clip.mediaSrc} params=`, clip.extractParams);
  }
  console.log("[Reproducer] Target frame:", bundle.marker.timelineFrame);
  console.log("[Reproducer] Target time:", bundle.marker.timelineTimeMs, "ms");
}

// ─── Register window API ──────────────────────────────────────────────────────

export function setCaptureOnExport(enabled: boolean): void {
  if (typeof window !== "undefined") {
    (window as unknown as Record<string, unknown>).__reproducer = {
      ...((window as unknown as Record<string, unknown>).__reproducer as Record<string, unknown> ?? {}),
      captureExportSnapshot: enabled,
      diagTargetFrame: _diagFrame,
      diagTargetTimeMs: _diagTimeMs,
    };
  }
  console.log(`[Reproducer] Capture-on-export: ${enabled ? "ENABLED" : "DISABLED"}`);
}

/**
 * Arm the Preview to capture its raw video source texture on the next frame.
 * When the frame is rendered, a download of the .rgba file is triggered.
 * Call this after pausing on the mismatching frame.
 */
export function capturePreviewNextFrame(): void {
  if (typeof window !== "undefined") {
    const repro = (window as unknown as Record<string, unknown>).__reproducer as Record<string, unknown>;
    if (repro) {
      repro.captureNextPreview = true;
      repro.captureNextPreviewPost = true;
      console.log("[Reproducer] Armed Preview capture for next frame. Seek to target and wait one frame cycle.");
    }
  }
}

if (typeof window !== "undefined") {
  (window as unknown as Record<string, unknown>).__reproducer = {
    markFrame: markCurrentFrame,
    capture: captureReproducer,
    captureAndDownload: captureAndDownload,
    download: downloadReproducerBundle,
    findExtractClips: findExtractClips,
    getTargetFrame: () => _diagFrame,
    getTargetTimeMs: () => _diagTimeMs,
    setCaptureOnExport: setCaptureOnExport,
    captureExportSnapshot: false,
    captureNextPreview: false,
    captureNextPreviewPost: false,
    capturePreviewNextFrame: capturePreviewNextFrame,
    _onCapture: (info: Record<string, unknown>) => {
      console.log("[Reproducer] Preview capture:", info);
    },
    diagTargetFrame: null,
    diagTargetTimeMs: null,
  };

  // Keyboard shortcuts if URL has ?diag=1
  if (window.location.search.includes("diag=1")) {
    window.addEventListener("keydown", (e: KeyboardEvent) => {
      if (e.key === "F9" && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        console.log("[Reproducer] F9 — marking current frame");
        markCurrentFrame();
      }
      if (e.key === "F10" && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        console.log("[Reproducer] F10 — capturing reproducer");
        captureAndDownload();
      }
    });
    console.log("[Reproducer] Registered: F9=markFrame F10=capture (active via ?diag=1)");
  }
}
