// Read-only UI reachability analysis.
// Builds the import graph of apps/editor-ui/src from Next.js entry points and
// reports files no production path imports. Dynamic, non-literal imports are
// not resolvable and are listed as a limitation, not silently assumed dead.
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";

const ROOT = "D:/Octavius_Studio_Native/apps/editor-ui/src";
const OUT = "D:/Octavius_Studio_Native/analysis-output/forensic-2026-12-21/ui_reachability.json";
const EXTS = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"];
const NEXT_ENTRY = /^(page|layout|template|route|default|error|loading|not-found)\.(tsx?|jsx?)$/;
const EXTRA_ROOTS = ["middleware.ts", "instrumentation.ts"];

function walk(dir, acc = []) {
  for (const name of readdirSync(dir)) {
    const full = path.join(dir, name);
    const st = statSync(full);
    if (st.isDirectory()) walk(full, acc);
    else if (EXTS.includes(path.extname(name))) acc.push(full);
  }
  return acc;
}

function resolveSpec(fromFile, spec) {
  let base;
  if (spec.startsWith("@/")) base = path.join(ROOT, spec.slice(2));
  else if (spec.startsWith(".")) base = path.resolve(path.dirname(fromFile), spec);
  else return null;
  base = base.split("?")[0];
  const candidates = [base, ...EXTS.map((e) => base + e), ...EXTS.map((e) => path.join(base, "index" + e))];
  for (const c of candidates) {
    try { if (statSync(c).isFile()) return c; } catch {}
  }
  return null;
}

const all = walk(ROOT);
const files = new Set(all.map((f) => path.resolve(f)));
const roots = all.filter((f) => NEXT_ENTRY.test(path.basename(f)) || EXTRA_ROOTS.includes(path.basename(f)));
const graph = new Map();
const dynamicUnresolved = [];
for (const f of all) {
  const text = readFileSync(f, "utf8");
  const specs = [];
  const re = /(?:from\s*|import\s*\(\s*|require\s*\(\s*|import\s+)["']([^"']+)["']/g;
  let m;
  while ((m = re.exec(text))) specs.push(m[1]);
  const deps = [];
  for (const s of specs) {
    const r = resolveSpec(f, s);
    if (r) deps.push(path.resolve(r));
  }
  graph.set(path.resolve(f), deps);
  if (/import\s*\(\s*[^"'\s]/.test(text)) dynamicUnresolved.push(path.relative(ROOT, f));
}

const seen = new Set();
const queue = roots.map((r) => path.resolve(r));
while (queue.length) {
  const cur = queue.pop();
  if (seen.has(cur)) continue;
  seen.add(cur);
  for (const d of graph.get(cur) ?? []) if (!seen.has(d)) queue.push(d);
}

const unreachable = [...files].filter((f) => !seen.has(f)).map((f) => path.relative(ROOT, f).replaceAll("\\", "/")).sort();
const reachable = [...seen].map((f) => path.relative(ROOT, f).replaceAll("\\", "/")).sort();
const lines = (rel) => readFileSync(path.join(ROOT, rel), "utf8").split("\n").length;
const groups = {};
for (const u of unreachable) {
  const key = u.split("/").slice(0, 3).join("/");
  groups[key] ??= { count: 0, lines: 0, files: [] };
  groups[key].count++;
  groups[key].lines += lines(u);
  groups[key].files.push(u);
}
writeFileSync(OUT, JSON.stringify({
  root: ROOT,
  roots: roots.map((r) => path.relative(ROOT, r).replaceAll("\\", "/")).sort(),
  total_files: files.size,
  reachable_count: reachable.length,
  unreachable_count: unreachable.length,
  unreachable_groups: groups,
  unreachable,
  limitation_dynamic_imports: dynamicUnresolved,
  note: "Static literal-import reachability from Next.js entry points. Tests are not roots. Files reachable only through a dynamic non-literal import or a runtime string registry would be listed unreachable incorrectly; cross-check before deletion."
}, null, 2));
console.log(`files=${files.size} reachable=${reachable.length} unreachable=${unreachable.length}`);
for (const [k, v] of Object.entries(groups).sort((a, b) => b[1].lines - a[1].lines).slice(0, 25)) {
  console.log(`${String(v.count).padStart(4)} files ${String(v.lines).padStart(7)} lines  ${k}`);
}
console.log("dynamic non-literal import sites:", dynamicUnresolved.length);
