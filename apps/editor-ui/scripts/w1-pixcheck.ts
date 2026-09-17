import { readFileSync } from "node:fs";
import { createCanvas } from "canvas";
import { fnv1a64Hex, renderSnapshotFrameToRgba } from "../src/features/editor/render/shared/golden-harness";
import { rustToBrowser } from "./w1-snapshot-codec";

// @ts-expect-error
globalThis.document = { createElement: (tag: string) => (tag === "canvas" ? createCanvas(1, 1) : (() => { throw new Error(`unhandled ${tag}`); })()) };
// @ts-expect-error
globalThis.Path2D = class { rect() {} };

async function main() {
  const fx = JSON.parse(readFileSync("../native-export-runtime/tests/parity-fixtures/01-plain.json", "utf8"));
  const snapshot = rustToBrowser(fx.snapshot);
  const rgba = await renderSnapshotFrameToRgba(snapshot, 0);
  const buf = Buffer.from(rgba.buffer);
  let nonBlack = 0;
  let maxR = 0, maxG = 0, maxB = 0;
  for (let i = 0; i < buf.length; i += 4) {
    const r = buf[i], g = buf[i + 1], b = buf[i + 2];
    if (r !== 0 || g !== 0 || b !== 0) nonBlack++;
    if (r > maxR) maxR = r;
    if (g > maxG) maxG = g;
    if (b > maxB) maxB = b;
  }
  console.log("size:", snapshot.width, "x", snapshot.height, "bytes:", buf.length);
  console.log("nonBlack:", nonBlack, "maxRGB:", maxR, maxG, maxB, "hash:", fnv1a64Hex(rgba));
  const stride = snapshot.width * 4;
  const row10 = buf.slice(10 * stride, 11 * stride);
  console.log("row10 sample:", Array.from(row10.slice(0, 16)));
}
main().catch((e) => { console.error(e); process.exit(1); });