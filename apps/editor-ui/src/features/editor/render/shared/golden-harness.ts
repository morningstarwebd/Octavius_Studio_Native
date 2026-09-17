/**
 * render/shared/golden-harness.ts — Golden-frame parity harness
 *
 * Renders the same frames through the snapshot → CanvasRenderer browser path
 * that the native runtime renders, and produces byte-level FNV-1a checksums
 * for automated per-feature diffing against the native golden manifest.
 *
 * The native counterpart lives at
 * native-export-runtime/tests/src/golden_capture.rs and must match bit-for-bit:
 *   - FNV-1a 64-bit (offset basis 0xcbf29ce484222325, prime 0x100000001b3)
 *   - manifest JSON shape (GoldenManifest / GoldenManifestEntry)
 *
 * This module requires a DOM (canvas). It is invoked from the browser export
 * path (e.g. a "golden capture" run) — NOT from the Node unit-test runner,
 * which cannot produce pixels.
 */

import type { ExportSnapshot } from "../export/types";
import { SnapshotEvaluationInput } from "./evaluation-input";
import { compileScene } from "./compile-scene";
import { evaluateSceneAtTime } from "./preview-evaluation";
import { buildRenderInstructions } from "./render-instruction-builder";
import { CanvasRenderer } from "./renderers/canvas-renderer";

// ─── FNV-1a (64-bit) ────────────────────────────────────────────────────────

// BigInt constants constructed from strings (not `0x...n` literals) so this
// module compiles under the editor's ES2020-below TS target.
export const FNV1A_OFFSET_BASIS = "0xcbf29ce484222325";
export const FNV1A_PRIME = "0x100000001b3";

/**
 * FNV-1a 64-bit checksum computed with BigInt so it exactly matches the Rust
 * u64 implementation (native-export-runtime/tests/src/golden_capture.rs).
 * Returns the canonical 16-hex-digit string.
 */
export function fnv1a64Hex(data: Uint8Array): string {
  const BASIS = BigInt(FNV1A_OFFSET_BASIS);
  const PRIME = BigInt(FNV1A_PRIME);
  const mask = (BigInt(1) << BigInt(64)) - BigInt(1);
  let hash = BASIS;
  for (let i = 0; i < data.length; i++) {
    hash = (hash ^ BigInt(data[i])) * PRIME;
    hash &= mask;
  }
  return hash.toString(16).padStart(16, "0");
}

// ─── Manifest types (mirror native GoldenManifest) ─────────────────────────

export interface GoldenManifestEntry {
  project: string;
  feature: string;
  frame_index: number;
  width: number;
  height: number;
  source: string;
  fnv1a: string;
}

export interface GoldenManifest {
  snapshot_hash: string;
  project: string;
  fps: number;
  entries: GoldenManifestEntry[];
}

// ─── Rendering ──────────────────────────────────────────────────────────────

/**
 * Render a single frame of a snapshot through the browser CanvasRenderer path
 * and return the raw RGBA pixel buffer (width*height*4).
 *
 * `resolveMedia` supplies decoded frames for video/image clips (browser callers
 * provide it; colormatte/text-only scenes can pass an empty resolver).
 */
export async function renderSnapshotFrameToRgba(
  snapshot: ExportSnapshot,
  frameIndex: number,
  resolveMedia?: (nodeId: string, localTimeMs: number) => Promise<CanvasImageSource | null>,
): Promise<Uint8Array> {
  const input = new SnapshotEvaluationInput(snapshot);
  const scene = compileScene(input);
  const timeMs = (frameIndex / snapshot.fps) * 1000;
  const evaluated = evaluateSceneAtTime(input, timeMs);

  const media = [];
  for (const clip of evaluated.clips) {
    if (clip.type !== "video" && clip.type !== "image") continue;
    if (!resolveMedia) continue;
    const node = scene.nodeIndex.get(clip.clipId);
    if (!node || node.kind !== "video") continue;
    const local = timeMs - node.displayFrom + node.trimFrom;
    const image = await resolveMedia(clip.clipId, local);
    if (image) media.push({ nodeId: node.id, image, timestampMs: timeMs });
  }

  const renderer = new CanvasRenderer();
  await renderer.initialize(snapshot.width, snapshot.height);
  const instructions = buildRenderInstructions(evaluated, media);
  renderer.renderFromInstructions(instructions, evaluated);
  const canvas = renderer.getCanvas()!;
  const ctx = canvas.getContext("2d")!;
  const imageData = ctx.getImageData(0, 0, snapshot.width, snapshot.height);
  renderer.dispose();
  return new Uint8Array(imageData.data.buffer.slice(0));
}

/**
 * Capture golden-frame checksums for a set of (feature, frame) samples.
 * Produces a manifest directly comparable to the native GoldenManifest.
 */
export async function captureGoldenManifest(
  snapshot: ExportSnapshot,
  samples: ReadonlyArray<{ feature: string; frameIndex: number }>,
  resolveMedia?: (nodeId: string, localTimeMs: number) => Promise<CanvasImageSource | null>,
): Promise<GoldenManifest> {
  const entries: GoldenManifestEntry[] = [];
  for (const sample of samples) {
    const rgba = await renderSnapshotFrameToRgba(snapshot, sample.frameIndex, resolveMedia);
    entries.push({
      project: snapshot.id,
      feature: sample.feature,
      frame_index: sample.frameIndex,
      width: snapshot.width,
      height: snapshot.height,
      source: "browser-preview",
      fnv1a: fnv1a64Hex(rgba),
    });
  }
  return {
    snapshot_hash: "",
    project: snapshot.id,
    fps: snapshot.fps,
    entries,
  };
}

// ─── Comparison ─────────────────────────────────────────────────────────────

export interface GoldenDiffResult {
  project: string;
  matches: number;
  mismatches: Array<{ feature: string; frame_index: number; native: string; browser: string }>;
  missing: Array<{ feature: string; frame_index: number }>;
}

/**
 * Diff a native manifest against a browser manifest. A feature+frame matches
 * only when the FNV-1a checksums are identical (byte-level parity).
 */
export function diffGoldenManifests(
  native: GoldenManifest,
  browser: GoldenManifest,
): GoldenDiffResult {
  const mismatches: GoldenDiffResult["mismatches"] = [];
  const missing: GoldenDiffResult["missing"] = [];
  let matches = 0;

  for (const nEntry of native.entries) {
    const bEntry = browser.entries.find(
      (e) => e.feature === nEntry.feature && e.frame_index === nEntry.frame_index,
    );
    if (!bEntry) {
      missing.push({ feature: nEntry.feature, frame_index: nEntry.frame_index });
      continue;
    }
    if (bEntry.fnv1a === nEntry.fnv1a) {
      matches++;
    } else {
      mismatches.push({
        feature: nEntry.feature,
        frame_index: nEntry.frame_index,
        native: nEntry.fnv1a,
        browser: bEntry.fnv1a,
      });
    }
  }

  return { project: native.project, matches, mismatches, missing };
}
