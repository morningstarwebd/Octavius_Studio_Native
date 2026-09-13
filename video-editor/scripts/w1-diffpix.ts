/**
 * scripts/w1-diffpix.ts — pixel-divergence locator for the W-1 parity loop.
 *
 * Compares native vs browser RGBA for each parity fixture and reports the
 * painted bbox per side, the divergent-pixel bbox, per-side exclusive colors
 * (evidence of which property one engine paints and the other skips), and an
 * RMS proxy over differing pixels.
 *
 * Usage:
 *   node --import tsx scripts/w1-diffpix.ts [feature ...]
 */
import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const OUT = "../native-export-runtime/tests/parity-fixtures/out/rgba";
const W = 640;
const H = 360;

const FIXTURES: Array<{ project: string; feature: string }> = [
  { project: "parity-01-plain", feature: "plain" },
  { project: "parity-02-box", feature: "box-shadow" },
  { project: "parity-03-effects", feature: "effects" },
  { project: "parity-04-gradient", feature: "gradient" },
  { project: "parity-05-spacing", feature: "spacing" },
  { project: "parity-06-transform", feature: "transform" },
  { project: "parity-07-perword", feature: "perword" },
  { project: "parity-08-torture", feature: "torture" },
];

interface BBox {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

function load(source: "native" | "browser", project: string, feature: string): Buffer {
  const p = join(OUT, `${project}_${source}_${feature}_0.rgba`);
  if (!existsSync(p)) throw new Error(`missing ${p}`);
  return readFileSync(p);
}

function pxAt(buf: Buffer, x: number, y: number): [number, number, number] {
  const i = (y * W + x) * 4;
  return [buf[i], buf[i + 1], buf[i + 2]];
}

function paintedBBox(buf: Buffer): BBox | null {
  let minX = W, minY = H, maxX = -1, maxY = -1;
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const [r, g, b] = pxAt(buf, x, y);
      if (r === 0 && g === 0 && b === 0) continue;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
  }
  if (maxX < 0) return null;
  return { minX, minY, maxX, maxY };
}

function addCount(m: Map<string, number>, key: string) {
  m.set(key, (m.get(key) ?? 0) + 1);
}

function topN(m: Map<string, number>, n: number): string[] {
  return [...m.entries()]
    .sort((a, b) => b[1] - a[1])
    .slice(0, n)
    .map(([k, v]) => `${k}(${v})`);
}

function bboxStr(b: BBox | null): string {
  if (!b) return "(none)";
  return `(${b.minX},${b.minY})-(${b.maxX},${b.maxY}) ${b.maxX - b.minX + 1}x${b.maxY - b.minY + 1}`;
}

function main() {
  const onlyFeatures = process.argv.slice(2);
  for (const fx of FIXTURES) {
    if (onlyFeatures.length > 0 && !onlyFeatures.includes(fx.feature)) continue;
    const n = load("native", fx.project, fx.feature);
    const b = load("browser", fx.project, fx.feature);

    const nBbox = paintedBBox(n);
    const bBbox = paintedBBox(b);

    let diffCount = 0;
    let sumSq = 0;
    let maxRawDiff = 0;
    let dMinX = W, dMinY = H, dMaxX = -1, dMaxY = -1;
    const onlyN = new Map<string, number>();
    const onlyB = new Map<string, number>();

    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const [rn, gn, bn] = pxAt(n, x, y);
        const [rb, gb, bb] = pxAt(b, x, y);
        if (rn === rb && gn === gb && bn === bb) continue;
        diffCount++;
        if (x < dMinX) dMinX = x;
        if (x > dMaxX) dMaxX = x;
        if (y < dMinY) dMinY = y;
        if (y > dMaxY) dMaxY = y;
        const d = Math.abs(rn - rb) + Math.abs(gn - gb) + Math.abs(bn - bb);
        sumSq += d * d;
        if (d > maxRawDiff) maxRawDiff = d;
        addCount(onlyN, `${rn},${gn},${bn}`);
        addCount(onlyB, `${rb},${gb},${bb}`);
      }
    }

    console.log(`\n=== ${fx.project} [${fx.feature}] ===`);
    console.log(`  native   bbox: ${bboxStr(nBbox)}`);
    console.log(`  browser  bbox: ${bboxStr(bBbox)}`);
    const rms = diffCount > 0 ? Math.sqrt(sumSq / diffCount) : 0;
    console.log(
      `  DIFF: ${diffCount}px  dbbox=(${dMinX},${dMinY})-(${dMaxX},${dMaxY})  rms=${rms.toFixed(2)}  maxDiff=${maxRawDiff}`,
    );
    console.log(`  native-only   colors: ${topN(onlyN, 8).join(" ")}`);
    console.log(`  browser-only  colors: ${topN(onlyB, 8).join(" ")}`);
  }
}

main();