// Diffs native (WGSL) vs preview (WebGL) RGBA frame dumps produced by:
//   - native: Rust `dump_native_parity_frames` test -> native_<kind>_<p>.rgba
//   - preview: verify/capture-preview.mjs -> preview_<kind>_<p>.rgba
//
// Prints per-frame MAE / max-diff and a pass/fail (MSE threshold).
// Usage: node verify/diff.mjs

import { readFileSync, existsSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";

const __dirname = dirname(fileURLToPath(import.meta.url));

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(buf) {
  let c = 0xffffffff;
  for (const b of buf) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const t = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([t, data])));
  return Buffer.concat([len, t, data, crc]);
}
function rgbaToPng(rgba, w, h) {
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 4 + 1)] = 0; // filter none
    rgba.copy(raw, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  }
  const idat = deflateSync(raw);
  return Buffer.concat([
    sig,
    chunk("IHDR", ihdr),
    chunk("IDAT", idat),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const OUT = process.env.TRANSITION_PARITY_DIR || "D:/caption-tool-master/verify/frames";
const THRESHOLD_MSE = 4.0; // pixels are 0..255 across 3 channels

function load(p) {
  if (!existsSync(p)) return null;
  return readFileSync(p);
}

function diff(a, b) {
  const n = Math.min(a.length, b.length);
  const px = n / 4;
  if (px === 0) return { mse: Infinity, max: 255, count: 0 };
  let sumSq = 0;
  let max = 0;
  for (let i = 0; i < n; i += 4) {
    for (let c = 0; c < 3; c++) {
      const d = Math.abs(a[i + c] - b[i + c]);
      sumSq += d * d;
      if (d > max) max = d;
    }
  }
  return { mse: sumSq / (px * 3), max, count: px };
}

// Driven by the authoritative catalog (verify/kind-manifest.json), generated
// from family-map.ts via generate-manifest.mjs. Native kind names only.
const MANIFEST = JSON.parse(readFileSync(join(__dirname, "kind-manifest.json"), "utf8"));
const KINDS = MANIFEST.map((e) => e.kind);
const PROGRESS = [0.0, 0.25, 0.5, 0.75, 1.0];

const familyOf = new Map(MANIFEST.map((e) => [e.kind, e.family]));
// Evidence report. The harness GENERATES this; it does not mutate the
// production PARITY_VERIFIED capability. Promotion is a separate, deliberate
// step (see verify/promote.mjs).
const report = {
  generatedAt: new Date().toISOString(),
  threshold: THRESHOLD_MSE,
  kinds: {},
};

let failures = 0;
let compared = 0;
for (const kind of KINDS) {
  const entry = {
    family: familyOf.get(kind) ?? null,
    checkpoints: [],
    worstMse: 0,
    status: "PASS",
  };
  for (const p of PROGRESS) {
    const tag = `${kind}_${Math.round(p * 100)}`;
    const nat = load(join(OUT, `native_${tag}.rgba`));
    const pre = load(join(OUT, `preview_${tag}.rgba`));
    if (!nat || !pre) {
      console.log(`MISSING ${tag}: native=${!!nat} preview=${!!pre}`);
      entry.checkpoints.push({ progress: p, mse: null, max: null, pass: false, missing: true });
      entry.status = "FAIL";
      failures++;
      continue;
    }
    const d = diff(nat, pre);
    const pass = d.mse <= THRESHOLD_MSE;
    entry.checkpoints.push({ progress: p, mse: +d.mse.toFixed(4), max: d.max, pass });
    if (!pass) entry.status = "FAIL";
    if (d.mse > entry.worstMse) entry.worstMse = +d.mse.toFixed(4);
    if (!pass) failures++;
    compared++;
    writeFileSync(join(OUT, `native_${tag}.png`), rgbaToPng(nat, 64, 64));
    writeFileSync(join(OUT, `preview_${tag}.png`), rgbaToPng(pre, 64, 64));
    console.log(
      `${pass ? "PASS" : "FAIL"} ${tag.padEnd(28)} mse=${d.mse.toFixed(2)} max=${d.max} (${d.count}px)`,
    );
  }
  report.kinds[kind] = entry;
}
writeFileSync(join(__dirname, "parity-report.json"), JSON.stringify(report, null, 2) + "\n");
console.log(`\nCompared ${compared} frames, ${failures} failing (threshold mse=${THRESHOLD_MSE}).`);
console.log(`Evidence written to verify/parity-report.json (${Object.keys(report.kinds).length} kinds).`);
process.exit(failures > 0 ? 1 : 0);
