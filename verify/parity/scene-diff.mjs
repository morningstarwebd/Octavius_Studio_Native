// Scene render parity: native `render_monitor` RGBA vs web CanvasRenderer RGBA.
// Same MSE<=4 threshold as the transition suite (verify/diff.mjs).

import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const dir = process.env.PARITY_DIR ?? process.cwd();
const THRESHOLD_MSE = 4.0;

const a = readFileSync(join(dir, "native_scene.rgba"));
const b = readFileSync(join(dir, "preview_scene.rgba"));
if (!existsSync(join(dir, "preview_scene.rgba"))) {
  console.log("SKIP scene-diff: preview_scene.rgba missing");
  process.exit(0);
}

const n = Math.min(a.length, b.length);
const px = n / 4;
let sumSq = 0;
let max = 0;
let differing = 0;
for (let i = 0; i < n; i += 4) {
  let dPixel = 0;
  for (let c = 0; c < 3; c++) {
    const d = Math.abs(a[i + c] - b[i + c]);
    sumSq += d * d;
    if (d > max) max = d;
    dPixel += d;
  }
  if (dPixel > 0) differing++;
}
const mse = sumSq / (px * 3);

const report = {
  generatedAt: new Date().toISOString(),
  threshold: THRESHOLD_MSE,
  pixels: px,
  mse: +mse.toFixed(4),
  maxChannelDiff: max,
  differingPixels: differing,
  status: mse <= THRESHOLD_MSE ? "PASS" : "FAIL",
  nativeFirstPixel: [a[0], a[1], a[2], a[3]],
  webFirstPixel: [b[0], b[1], b[2], b[3]],
};
writeFileSync(join(dir, "scene-diff.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
console.log(report.status === "PASS" ? "SCENE PARITY PASS" : "SCENE PARITY FAIL");
