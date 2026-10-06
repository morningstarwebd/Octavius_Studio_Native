/**
 * media/probe/browser-probe.ts
 *
 * Fast-path probe using HTMLMediaElement / Image. Answers "can the browser
 * open it, and what are its basic dimensions/duration/fps?" immediately.
 * Rotation, exact codecs, VFR and HDR are left to the deep probe (MediaInfo).
 */

import type { MediaProbeResult, MediaStreamInfo, ProbeSource } from "../types";
import { estimatedValue, exactValue, inferredValue } from "../types";
import { detectContainer, readHeader, type ContainerDetection } from "../detect/magic-bytes";
import { getExtensionHint } from "../detect/extension";
import { deriveKind, type MediaKind } from "../kinds";
import type { MediaProbeProvider } from "./probe-provider";

const SOURCE: ProbeSource = "browser";

export async function readFileHeader(file: File, size = 4096): Promise<Uint8Array> {
  const buffer = await file.slice(0, size).arrayBuffer();
  return new Uint8Array(buffer);
}

export function detectContainerFromFile(file: File, header: Uint8Array): ContainerDetection {
  const byMagic = detectContainer(header);
  if (byMagic.confidence !== "unknown") return byMagic;
  const hint = getExtensionHint(file.name);
  if (hint) {
    // The file name's KIND rides along with the container id.
    //
    // It has to. ISO-BMFF and Matroska hold both pictures and samples, so a
    // container id cannot decide whether `.m4a` is audio or whether a `.mkv` is
    // — yet the container id is all this function returns, and its callers
    // derived the timeline track family from it. Carrying the name's kind is
    // what keeps an `.m4a` off a video track.
    return {
      container: hint.container,
      kind: hint.kind,
      confidence: "inferred",
      signature: `ext/${hint.container}`,
    };
  }
  return byMagic;
}

function videoStream(stats: {
  width: number;
  height: number;
  fps: number;
  durationMs: number;
  frameRateMode?: "CFR" | "VFR";
}): MediaStreamInfo {
  return {
    index: 0,
    kind: "video",
    codec: "unknown",
    codecName: "unknown",
    width: stats.width,
    height: stats.height,
    frameRate: estimatedValue(stats.fps, SOURCE),
    frameRateMode: stats.frameRateMode ? exactValue(stats.frameRateMode, SOURCE) : undefined,
  };
}

function audioStream(stats: { durationMs: number }): MediaStreamInfo {
  return {
    index: 0,
    kind: "audio",
    codec: "unknown",
    codecName: "unknown",
  };
}

function result(
  container: ContainerDetection,
  kind: MediaKind,
  streams: MediaStreamInfo[],
  durationMs: number,
  width: number,
  height: number,
  fps: number,
  diagnostics: MediaProbeResult["diagnostics"],
): MediaProbeResult {
  const video = streams.find((s) => s.kind === "video") as Extract<MediaStreamInfo, { kind: "video" }> | undefined;
  return {
    version: 1,
    source: SOURCE,
    container: container.container,
    containerName: container.signature,
    streams,
    durationMs: estimatedValue(durationMs, SOURCE),
    frameRate: video?.frameRate,
    rotation: undefined,
    color: undefined,
    diagnostics,
  };
}

function videoElementProbe(file: File): Promise<{ durationMs: number; width: number; height: number; fps: number }> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const video = document.createElement("video");
    video.preload = "metadata";
    video.muted = true;
    video.playsInline = true;
    let settled = false;

    const cleanup = () => {
      video.removeAttribute("src");
      URL.revokeObjectURL(url);
    };

    video.onloadedmetadata = () => {
      try {
        let fps = 30;
        const q = video.getVideoPlaybackQuality?.();
        if (q && q.totalVideoFrames > 0 && Number.isFinite(video.duration) && video.duration > 0) {
          fps = Math.round(q.totalVideoFrames / video.duration);
        }
        if (!Number.isFinite(fps) || fps < 1) fps = 30;
        settled = true;
        resolve({
          durationMs: Number.isFinite(video.duration) ? video.duration * 1000 : 10_000,
          width: video.videoWidth || 1920,
          height: video.videoHeight || 1080,
          fps,
        });
      } finally {
        cleanup();
      }
    };
    video.onerror = () => {
      if (settled) return;
      settled = true;
      cleanup();
      reject(new Error("Browser could not read video metadata"));
    };
    video.src = url;
  });
}

function audioElementProbe(file: File): Promise<{ durationMs: number }> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const audio = document.createElement("audio");
    audio.preload = "metadata";
    let settled = false;

    const cleanup = () => {
      audio.removeAttribute("src");
      URL.revokeObjectURL(url);
    };

    audio.onloadedmetadata = () => {
      try {
        settled = true;
        resolve({ durationMs: Number.isFinite(audio.duration) ? audio.duration * 1000 : 10_000 });
      } finally {
        cleanup();
      }
    };
    audio.onerror = () => {
      if (settled) return;
      settled = true;
      cleanup();
      reject(new Error("Browser could not read audio metadata"));
    };
    audio.src = url;
  });
}

function imageElementProbe(file: File): Promise<{ width: number; height: number }> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      URL.revokeObjectURL(url);
      resolve({ width: img.naturalWidth || 1920, height: img.naturalHeight || 1080 });
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error("Browser could not decode image"));
    };
    img.src = url;
  });
}

export class BrowserProbeProvider implements MediaProbeProvider {
  readonly name = "browser";
  readonly priority = 10;

  supports(file: File): boolean {
    if (typeof document === "undefined") return false;
    if (file.size === 0) return false;
    if (file.size > 4 * 1024 * 1024 * 1024) return false;
    return true;
  }

  async probe(file: File): Promise<MediaProbeResult> {
    try {
      const header = await readFileHeader(file);
      const container = detectContainerFromFile(file, header);
      // The file name's kind is honoured for the containers that hold both
      // pictures and samples, so an `.m4a` or an audio-only `.mkv` is not
      // mistaken for a video clip and stranded on a video track.
      const kind: MediaKind = deriveKind({
        container: container.container,
        hintedKind: container.kind,
      });

      if (kind === "image") {
        try {
          const dims = await imageElementProbe(file);
          return result(
            container,
            "image",
            [],
            5000,
            dims.width,
            dims.height,
            0,
            [{ code: "OK", severity: "info", message: "Image loaded.", container: container.container }],
          );
        } catch {
          return result(
            container,
            "image",
            [],
            5000,
            1920,
            1080,
            0,
            [{ code: "NO_PROBE_RESULT", severity: "error", message: "Browser could not decode the image.", container: container.container }],
          );
        }
      }

      // Try video first (most containers), then audio.
      try {
        const v = await videoElementProbe(file);
        return result(
          container,
          "video",
          [videoStream({ ...v, durationMs: v.durationMs })],
          v.durationMs,
          v.width,
          v.height,
          v.fps,
          [{ code: "OK", severity: "info", message: "Video metadata loaded.", container: container.container }],
        );
      } catch {
        try {
          const a = await audioElementProbe(file);
          return result(
            container,
            "audio",
            [audioStream({ durationMs: a.durationMs })],
            a.durationMs,
            0,
            0,
            0,
            [{ code: "OK", severity: "info", message: "Audio metadata loaded.", container: container.container }],
          );
        } catch {
          return result(
            container,
            "video",
            [],
            10_000,
            0,
            0,
            30,
            [
              {
                code: "NO_PROBE_RESULT",
                severity: "error",
                message: "The browser could not open this media.",
                suggestion: "A deep probe will attempt to identify the container and codec.",
                container: container.container,
              },
            ],
          );
        }
      }
    } catch (error) {
      return {
        version: 1,
        source: SOURCE,
        container: "unknown",
        streams: [],
        durationMs: inferredValue(0, SOURCE),
        diagnostics: [
          { code: "CORRUPT_MEDIA", severity: "error", message: `Unable to read file: ${error instanceof Error ? error.message : String(error)}` },
        ],
      };
    }
  }
}

export const browserProbeProvider = new BrowserProbeProvider();
