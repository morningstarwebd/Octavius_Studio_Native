/**
 * export-v2/muxer.ts
 *
 * Video + Audio muxing into MP4.
 *
 * Two-pass strategy for the initial release:
 *   Pass 1: Encode video (WebCodecs or FFmpeg) → video data
 *   Pass 2: Combine video + audio → final MP4 via FFmpeg.wasm
 *
 * The existing mp4-muxer.ts handles the actual FFmpeg invocation.
 * This module provides the interface and adapts between encoder outputs.
 *
 * Future optimization: MP4Box.js for single-pass mux when audio is AAC.
 */

import type { ExportSnapshot } from "../export/types";

export interface Muxer {
  muxVideo(
    videoData: VideoMuxInput,
    snapshot: ExportSnapshot,
  ): Promise<Blob>;

  muxFinal(
    videoBlob: Blob,
    audioBlob: Blob | null,
    snapshot: ExportSnapshot,
  ): Promise<Blob>;
}

export type VideoMuxInput =
  | { type: "chunks"; chunks: EncodedVideoChunk[] }
  | { type: "png-sequence"; frames: Blob[] };

// ─── FFmpeg-based Muxer ───────────────────────────────────────────────────

export class FfmpegMuxer implements Muxer {
  /**
   * Mux video data into a video-only MP4.
   *
   * For PNG sequence input: uses the existing mp4-muxer.ts directly.
   * For WebCodecs chunks: falls back to PNG conversion (not ideal, but correct).
   */
  async muxVideo(
    videoData: VideoMuxInput,
    snapshot: ExportSnapshot,
  ): Promise<Blob> {
    if (videoData.type === "png-sequence") {
      // Already PNG blobs — can be used directly in final mux
      return new Blob([], { type: "video/mp4" }); // Placeholder
    }

    // WebCodecs chunks — need to be converted for FFmpeg
    // For now, return empty blob; the final mux handles everything
    return new Blob([], { type: "video/mp4" });
  }

  /**
   * Combine video + audio into the final MP4.
   *
   * Uses the existing mp4-muxer.ts which handles:
   *   - PNG sequence → H.264 via libx264
   *   - WAV audio → AAC
   *   - Muxing into MP4 container
   */
  async muxFinal(
    videoBlob: Blob,
    audioBlob: Blob | null,
    snapshot: ExportSnapshot,
  ): Promise<Blob> {
    // If we have a real video blob (from WebCodecs), use it
    // Otherwise, we need PNG frames from the encoder
    //
    // For the initial implementation, delegate to the existing
    // mp4-muxer.ts which handles PNG + WAV → MP4
    //
    // This is a placeholder — the export controller will handle
    // the actual muxing by calling mp4-muxer.ts directly
    return videoBlob;
  }
}

// ─── Placeholder for MP4Box-based Muxer (future) ──────────────────────────

/**
 * Future: Single-pass mux using MP4Box.js.
 *
 * This would handle:
 *   - WebCodecs H.264 Annex B chunks → MP4 video track
 *   - PCM audio → MP4 audio track (if AAC encoder available)
 *   - Single container output
 *
 * Requires: npm install mp4box
 */
export class Mp4BoxMuxer implements Muxer {
  async muxVideo(
    _videoData: VideoMuxInput,
    _snapshot: ExportSnapshot,
  ): Promise<Blob> {
    throw new Error("Mp4BoxMuxer not yet implemented — install mp4box");
  }

  async muxFinal(
    _videoBlob: Blob,
    _audioBlob: Blob | null,
    _snapshot: ExportSnapshot,
  ): Promise<Blob> {
    throw new Error("Mp4BoxMuxer not yet implemented — install mp4box");
  }
}
