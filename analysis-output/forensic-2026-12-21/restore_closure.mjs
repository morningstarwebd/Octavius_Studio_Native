// Restore the deleted-file closure from an existing worktree, but only when
// the worktree copy's byte size matches the pre-deletion census record.
import { readFileSync, existsSync, statSync, copyFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const REPO = "D:/Octavius_Studio_Native";
const SRC = path.join(REPO, "apps/editor-ui/src");
const WT = "C:/Users/jishu/.codex/worktrees/phase2b-color-matte/Octavius_Studio_Native";
const census = JSON.parse(readFileSync(path.join(REPO, "analysis-output/forensic-2026-12-21/REPOSITORY_FILES.json"), "utf8"));
const sizeByRel = new Map(census.map((f) => [f.path, f.bytes]));
const EXTS = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".d.ts"];

const seeds = [
  "components/ui/interrupt-prompt.tsx",
  "hooks/animation/use-canvas-frame.ts",
  "hooks/animation/use-meter-frame.ts",
  "hooks/animation/use-raf-ticker.ts",
  "hooks/animation/use-scope-capture.ts",
  "features/editor/menu-item/captions.tsx",
  "features/editor/utils/captions.ts",
  "features/editor/control-item/common/caption-words.tsx",
  "features/editor/control-item/common/text/index.tsx",
  "features/editor/control-item/common/text/part_01.tsx",
  "features/editor/control-item/common/text/part_02.tsx",
  "features/editor/menu-item/texts.tsx",
  "features/editor/control-item/common/caption-colors.tsx",
];
const queue = [...seeds];
const seen = new Set();
const restored = [];
const unresolved = [];
const mismatched = [];

function resolve(spec, fromRel) {
  let base;
  if (spec.startsWith("@/")) base = path.join(SRC, spec.slice(2));
  else if (spec.startsWith(".")) base = path.resolve(path.dirname(path.join(SRC, fromRel)), spec);
  else return null;
  for (const c of [base, ...EXTS.map((e) => base + e), ...EXTS.map((e) => path.join(base, "index" + e))]) {
    const rel = path.relative(SRC, c).replaceAll("\\", "/");
    const inRepo = (() => { try { return statSync(c).isFile(); } catch { return false; } })();
    const inWt = existsSync(path.join(WT, "apps/editor-ui/src", rel));
    if (inRepo || inWt) return rel;
  }
  return null;
}

while (queue.length) {
  const rel = queue.pop();
  if (seen.has(rel)) continue;
  seen.add(rel);
  const abs = path.join(SRC, rel);
  if (!existsSync(abs)) { unresolved.push(rel); continue; }
  const text = readFileSync(abs, "utf8");
  const re = /(?:from\s*|import\s*\(\s*|require\s*\(\s*|import\s+)["']([^"']+)["']/g;
  let m;
  while ((m = re.exec(text))) {
    if (!m[1].startsWith(".") && !m[1].startsWith("@/")) continue;
    const target = resolve(m[1], rel);
    if (target && !existsSync(path.join(SRC, target))) queue.push(target);
  }
}

// Second pass: restore every unresolved file whose worktree size matches the census.
const stillMissing = [];
for (const rel of unresolved) {
  const wtAbs = path.join(WT, "apps/editor-ui/src", rel);
  const expected = sizeByRel.get("apps/editor-ui/src/" + rel);
  if (!existsSync(wtAbs)) { stillMissing.push({ rel, reason: "not in worktree" }); continue; }
  const actual = statSync(wtAbs).size;
  if (expected !== undefined && actual !== expected) { mismatched.push({ rel, expected, actual }); continue; }
  const dest = path.join(SRC, rel);
  copyFileSync(wtAbs, dest);
  restored.push(rel);
}
writeFileSync(path.join(REPO, "analysis-output/forensic-2026-12-21/restore_closure_report.json"), JSON.stringify({ restored, mismatched, still_missing: stillMissing }, null, 2));
console.log(`restored=${restored.length}`);
restored.forEach((r) => console.log("  restored " + r));
mismatched.forEach((r) => console.log(`  SIZE MISMATCH ${r.rel} expected=${r.expected} worktree=${r.actual}`));
stillMissing.forEach((r) => console.log(`  STILL MISSING ${r.rel} (${r.reason})`));
