// Generates verify/kind-manifest.json from the editor's authoritative
// transition catalog (family-map.ts -> FAMILY_OF_KIND).
//
// This is the SINGLE SOURCE for the Preview-vs-Native parity test matrix.
// Run it deliberately whenever the transition catalog changes:
//   node verify/generate-manifest.mjs
// The emitted kind-manifest.json is consumed by capture-preview.mjs,
// diff.mjs, and (indirectly) the Rust dump_native_parity_frames test.
// No kind list is hand-maintained in more than one place.

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const srcPath = join(
  here,
  "..",
  "video-editor",
  "src",
  "features",
  "editor",
  "transitions",
  "family-map.ts",
);
const src = readFileSync(srcPath, "utf8");

const start = src.indexOf("export const FAMILY_OF_KIND");
if (start < 0) throw new Error("FAMILY_OF_KIND not found in family-map.ts");
const end = src.indexOf("};", start);
if (end < 0) throw new Error("FAMILY_OF_KIND block not terminated");
const block = src.slice(start, end);

// Keys may be quoted ("wipe") or barewords (wipe, fade, slide, push, ...).
const re = /(?:"([^"]+)"|([A-Za-z_][\w-]*)):\s*"(blend|wipe|transform|distortion|perspective|overlay)"/g;
const kinds = [];
let m;
while ((m = re.exec(block)) !== null) {
  kinds.push({ kind: m[1] ?? m[2], family: m[3] });
}

const outPath = join(here, "kind-manifest.json");
writeFileSync(outPath, JSON.stringify(kinds, null, 2) + "\n");
console.log(`Wrote ${kinds.length} kinds to ${outPath}`);
