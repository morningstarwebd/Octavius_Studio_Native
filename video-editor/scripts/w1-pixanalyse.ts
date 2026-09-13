import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const OUT = "../native-export-runtime/tests/parity-fixtures/out/rgba";

function analyze(path: string, w: number, h: number) {
  if (!existsSync(path)) return null;
  const buf = readFileSync(path);
  let minX = w, minY = h, maxX = -1, maxY = -1;
  const colorCounts = new Map<string, number>();
  const alphaCounts = new Map<number, number>();
  let colored = 0;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      const r = buf[i], g = buf[i + 1], b = buf[i + 2], a = buf[i + 3];
      if (a === 0) continue;
      if (r !== 0 || g !== 0 || b !== 0) {
        colored++;
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
        const key = `${r},${g},${b},${a}`;
        colorCounts.set(key, (colorCounts.get(key) ?? 0) + 1);
        alphaCounts.set(a, (alphaCounts.get(a) ?? 0) + 1);
      }
    }
  }
  const sorted = [...colorCounts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 8);
  const alphas = [...alphaCounts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 8);
  return { colored, bbox: { minX, minY, maxX, maxY, width: maxX - minX + 1, height: maxY - minY + 1 }, topColors: sorted, topAlphas: alphas };
}

const W = 640, H = 360;
for (const name of ["parity-01-plain"]) {
  const n = analyze(join(OUT, `${name}_native_plain_0.rgba`), W, H);
  const b = analyze(join(OUT, `${name}_browser_plain_0.rgba`), W, H);
  console.log("NATIVE:", JSON.stringify(n, null, 2));
  console.log("BROWSER:", JSON.stringify(b, null, 2));
}