// Read-only: compute the UI dead set and protect every dead file reachable
// (transitively) from any test, so deleting the clean clusters cannot break a
// preserved test-only file.
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";

const APP = "D:/Octavius_Studio_Native/apps/editor-ui";
const SRC = path.join(APP, "src");
const TESTS = path.join(APP, "tests");
const OUT = "D:/Octavius_Studio_Native/analysis-output/forensic-2026-12-21/CLEANUP_UI_DEAD_LIST.json";
const EXTS = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"];

const reach = JSON.parse(readFileSync("D:/Octavius_Studio_Native/analysis-output/forensic-2026-12-21/ui_reachability.json", "utf8"));
const dead = new Set(reach.unreachable.filter((p) => p !== "features/editor/rotoscope/browser/rotoscope.worker.ts"));

function walk(dir, acc = []) {
  for (const name of readdirSync(dir)) {
    const full = path.join(dir, name);
    if (statSync(full).isDirectory()) walk(full, acc);
    else if (EXTS.includes(path.extname(name))) acc.push(full);
  }
  return acc;
}
function resolveFrom(fromFile, spec) {
  let base;
  if (spec.startsWith("@/")) base = path.join(SRC, spec.slice(2));
  else if (spec.startsWith(".")) base = path.resolve(path.dirname(fromFile), spec);
  else return null;
  base = base.split("?")[0];
  for (const c of [base, ...EXTS.map((e) => base + e), ...EXTS.map((e) => path.join(base, "index" + e))]) {
    try { if (statSync(c).isFile()) return c; } catch {}
  }
  return null;
}
function importsOf(file) {
  const text = readFileSync(file, "utf8");
  const re = /(?:from\s*|import\s*\(\s*|require\s*\(\s*|import\s+)["']([^"']+)["']/g;
  const out = [];
  let m;
  while ((m = re.exec(text))) { const r = resolveFrom(file, m[1]); if (r) out.push(path.resolve(r)); }
  return out;
}

// Full src import graph.
const srcFiles = walk(SRC);
const graph = new Map(srcFiles.map((f) => [path.resolve(f), importsOf(f)]));

// Every dead file transitively reachable from any test import is test-protected.
const testFiles = walk(TESTS).filter((f) => f.endsWith(".test.ts") || f.endsWith(".test.tsx"));
const protectedDead = new Map();
for (const t of testFiles) {
  const seen = new Set();
  const stack = importsOf(t);
  while (stack.length) {
    const cur = stack.pop();
    if (seen.has(cur)) continue;
    seen.add(cur);
    for (const d of graph.get(cur) ?? []) if (!seen.has(d)) stack.push(d);
  }
  for (const s of seen) {
    const rel = path.relative(SRC, s).replaceAll("\\", "/");
    if (dead.has(rel)) {
      if (!protectedDead.has(rel)) protectedDead.set(rel, new Set());
      protectedDead.get(rel).add(path.relative(APP, t).replaceAll("\\", "/"));
    }
  }
}

const records = [...dead].sort().map((rel) => {
  const refs = [...(protectedDead.get(rel) ?? [])].sort();
  let lines = 0;
  try { lines = readFileSync(path.join(SRC, rel), "utf8").split("\n").length; } catch { lines = 0; }
  let action;
  if (rel.endsWith(".d.ts")) action = "preserve: ambient declaration file (globally included; no importer by design)";
  else if (refs.length > 0) action = "decide: delete code+test, or wire into a product path";
  else if (rel.startsWith("features/editor/menu-item/")) action = "delete with menu-item cluster";
  else if (rel.startsWith("features/editor/control-item/")) action = "delete with control-item dead cluster";
  else action = "delete candidate (no production importer, no test closure)";
  return { path: rel, lines, test_closure: refs, action };
});
const summary = {};
for (const r of records) summary[r.action] = (summary[r.action] ?? 0) + 1;
writeFileSync(OUT, JSON.stringify({
  generated_at: "2026-12-21",
  method: "Static literal-import reachability from Next.js entry points (ui_reachability.mjs) plus TRANSITIVE test-closure protection (this script). Worker entry rotoscope.worker.ts excluded. No real non-literal dynamic import exists.",
  caveats: ["Tests are not production roots.", "Runtime string-based registries would not be seen.", "Re-verify before deletion."],
  count: records.length,
  total_lines: records.reduce((a, r) => a + r.lines, 0),
  summary,
  records
}, null, 2));
for (const [k, v] of Object.entries(summary)) console.log(`${v} x ${k}`);
console.log(`test-protected dead files: ${protectedDead.size}`);
