/**
 * scripts/w1-browser.ts — W-1 parity harness: browser producer.
 *
 * Loads the SHARED parity fixtures (native-export-runtime/tests/parity-fixtures,
 * native snake_case wire format), converts each to the browser's camelCase
 * ExportSnapshot, renders each (feature, frame) sample through the golden
 * harness browser path (compileScene → evaluateSceneAtTime →
 * buildRenderInstructions → CanvasRenderer) and writes, to the same out dir:
 *   - browser.manifest.json — GoldenManifest (FNV-1a per sample)
 *   - rgba/<project>_browser_<feature>_<frame>.rgba — raw RGBA for MSE/SSIM diff
 *
 * The native twin is tests/tests/w1_parity_harness.rs. The diff step compares
 * the two manifests (FNV-equal OR MSE/SSIM threshold).
 *
 * Run from video-editor/ with:
 *   node --import tsx scripts/w1-browser.ts
 */
import { readFileSync, writeFileSync, readdirSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { createCanvas, registerFont } from "canvas";
import { fnv1a64Hex, renderSnapshotFrameToRgba } from "../src/features/editor/render/shared/golden-harness";
import { rustToBrowser } from "./w1-snapshot-codec";
import type { ExportSnapshot } from "../src/features/editor/render/export/types";

// Register the SAME Inter-Regular.ttf bytes the native producer loads, so both
// sides rasterize identical font geometry (W-1 font-mismatch fix).
registerFont("../native-export-runtime/crates/evaluation/fonts/Inter-Regular.ttf", {
  family: "Inter",
});

// ─── Node-canvas shims for the CanvasRenderer (requires a DOM) ─────────────
// Minimal DOM shim for headless golden capture — node-canvas's Canvas is
// structurally incompatible with the DOM Document factory, hence the cast.
(globalThis as { document: unknown }).document = {
  createElement: (tag: string): unknown => {
    if (tag === "canvas") return createCanvas(1, 1);
    throw new Error(`W-1: unhandled document.createElement("${tag}")`);
  },
};
// @ts-expect-error - Path2D shim (node-canvas lacks the global; crop clipping
// path uses only rect()).
globalThis.Path2D = class {
  private ops: Array<["rect", number, number, number, number]> = [];
  rect(x: number, y: number, w: number, h: number) {
    this.ops.push(["rect", x, y, w, h]);
  }
  _apply(ctx: unknown) {
    for (const op of this.ops) (ctx as { rect(x: number, y: number, w: number, h: number): void }).rect(op[1], op[2], op[3], op[4]);
  }
};

// ─── Main ──────────────────────────────────────────────────────────────────

const FIXTURES_DIR = "../native-export-runtime/tests/parity-fixtures";
const OUT_DIR = join(FIXTURES_DIR, "out");

interface ParityFixture {
  snapshot: Record<string, unknown>;
  samples: Array<{ feature: string; frame_index: number }>;
}

async function main(): Promise<void> {
  const files = readdirSync(FIXTURES_DIR)
    .filter((f) => f.endsWith(".json"))
    .sort();
  if (files.length === 0) throw new Error(`No parity fixtures found in ${FIXTURES_DIR}`);

  mkdirSync(join(OUT_DIR, "rgba"), { recursive: true });
  const entries: Array<Record<string, unknown>> = [];

  for (const file of files) {
    const raw = JSON.parse(readFileSync(join(FIXTURES_DIR, file), "utf8")) as ParityFixture;
    const snapshot = rustToBrowser(raw.snapshot);
    const width = snapshot.width;
    const height = snapshot.height;

    for (const sample of raw.samples) {
      const rgba = await renderSnapshotFrameToRgba(snapshot, sample.frame_index);
      const hash = fnv1a64Hex(rgba);
      const dump = join(
        OUT_DIR,
        "rgba",
        `${snapshot.id}_browser_${sample.feature}_${sample.frame_index}.rgba`,
      );
      writeFileSync(dump, Buffer.from(rgba.buffer));
      entries.push({
        project: snapshot.id,
        feature: sample.feature,
        frame_index: sample.frame_index,
        width,
        height,
        source: "browser-preview",
        fnv1a: hash,
      });
      console.log(`[W1][BROWSER] ${snapshot.id} / ${sample.feature} / frame ${sample.frame_index} = ${hash}`);
    }
  }

  const manifest = {
    snapshot_hash: "",
    project: "parity",
    fps: 30,
    entries,
  };
  const manifestPath = join(OUT_DIR, "browser.manifest.json");
  writeFileSync(manifestPath, JSON.stringify(manifest, null, 2));
  console.log(`[W1] browser manifest written to ${manifestPath}`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
