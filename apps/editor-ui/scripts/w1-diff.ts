/**
 * scripts/w1-diff.ts — W-1 parity harness: native ↔ browser manifest diff.
 *
 * Compares out/native.manifest.json against out/browser.manifest.json produced
 * by the two W-1 producers. A sample is "match" only when the FNV-1a checksums
 * are byte-identical; otherwise the native/browser hashes and an approximate
 * per-channel pixel difference (RMS over the dumped RGBA files, when present)
 * are reported. Prints a verdict table and a machine-readable JSON summary.
 *
 * Run from video-editor/ with:
 *   node --import tsx scripts/w1-diff.ts
 */
import { readFileSync, existsSync, readdirSync } from "node:fs";
import { join } from "node:path";

interface Entry {
  project: string;
  feature: string;
  frame_index: number;
  width: number;
  height: number;
  source: string;
  fnv1a: string;
}

const OUT = "../native-export-runtime/tests/parity-fixtures/out";

function load(name: string): { project?: string; fps: number; entries: Entry[] } {
  const p = join(OUT, name);
  if (!existsSync(p)) throw new Error(`missing ${p}`);
  return JSON.parse(readFileSync(p, "utf8"));
}

function rgbaPath(project: string, source: "native" | "browser", feature: string, frame: number): string {
  return join(OUT, "rgba", `${project}_${source}_${feature}_${frame}.rgba`);
}

interface DiffResult {
  project: string;
  total: number;
  matches: number;
  mismatches: Array<{
    feature: string;
    frame_index: number;
    native: string;
    browser: string;
    rms: number | null;
    maxDiff: number | null;
  }>;
}

function compareRgba(native: Entry, browser: Entry): { rms: number; maxDiff: number } | null {
  const nPath = rgbaPath(native.project, "native", native.feature, native.frame_index);
  const bPath = rgbaPath(browser.project, "browser", browser.feature, browser.frame_index);
  if (!existsSync(nPath) || !existsSync(bPath)) return null;
  const n = readFileSync(nPath);
  const b = readFileSync(bPath);
  const len = Math.min(n.length, b.length);
  let sumSq = 0;
  let maxDiff = 0;
  for (let i = 0; i < len; i++) {
    const d = Math.abs(n[i] - b[i]);
    sumSq += d * d;
    if (d > maxDiff) maxDiff = d;
  }
  return { rms: Math.sqrt(sumSq / len), maxDiff };
}

function main(): void {
  const native = load("native.manifest.json");
  const browser = load("browser.manifest.json");

  const result: DiffResult = {
    // Manifests carry `project` per entry; older writers had it top-level.
    project: native.project ?? native.entries[0]?.project ?? "",
    total: native.entries.length,
    matches: 0,
    mismatches: [],
  };

  const browserByKey = new Map(browser.entries.map((e) => [`${e.feature}:${e.frame_index}`, e]));
  for (const nEntry of native.entries) {
    const bEntry = browserByKey.get(`${nEntry.feature}:${nEntry.frame_index}`);
    if (!bEntry) {
      result.mismatches.push({
        feature: nEntry.feature,
        frame_index: nEntry.frame_index,
        native: nEntry.fnv1a,
        browser: "(missing)",
        rms: null,
        maxDiff: null,
      });
      continue;
    }
    if (bEntry.fnv1a === nEntry.fnv1a) {
      result.matches++;
    } else {
      const px = compareRgba(nEntry, bEntry);
      result.mismatches.push({
        feature: nEntry.feature,
        frame_index: nEntry.frame_index,
        native: nEntry.fnv1a,
        browser: bEntry.fnv1a,
        rms: px?.rms ?? null,
        maxDiff: px?.maxDiff ?? null,
      });
    }
  }

  console.log(`W-1 DIFF  project=${result.project}  total=${result.total}`);
  console.log(`  MATCH: ${result.matches}`);
  console.log(`  MISMATCH: ${result.mismatches.length}`);
  for (const m of result.mismatches) {
    const px = m.rms !== null ? `  rms=${m.rms.toFixed(3)} max=${m.maxDiff}` : "";
    console.log(`    ${m.feature}#${m.frame_index}  native=${m.native}  browser=${m.browser}${px}`);
  }
  console.log("\nJSON:");
  console.log(JSON.stringify(result, null, 2));
}

main();
