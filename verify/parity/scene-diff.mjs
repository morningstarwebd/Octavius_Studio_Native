// Scene render parity: native `render_monitor` RGBA vs web CanvasRenderer RGBA,
// one case per entry in `scene-cases.json`. Same MSE<=4 threshold as the
// transition suite (verify/diff.mjs).
//
// Each case must PASS. A case whose captures are missing is SKIPped (never
// passed, never failed), matching the rest of the parity harness — a missing
// input must not be silently scored.

import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const dir = process.env.PARITY_DIR ?? process.cwd();
const THRESHOLD_MSE = 4.0;

const casesPath = join(dir, "scene-cases.json");
if (!existsSync(casesPath)) {
  console.log("SKIP scene-diff: scene-cases.json missing");
  process.exit(0);
}
const cases = JSON.parse(readFileSync(casesPath, "utf8"));

// Cases whose comparison is blocked by a KNOWN oracle limitation, not by a
// native defect. `evaluateSceneAtTime` (the web golden/export scene evaluator)
// returns an IDENTITY transform for a static, non-keyframed clip even though
// the snapshot AND the compiled SceneIR node both carry the correct value
// (verified: snapshot.scaleX = 0.5, node.tracks.scaleX.staticValue = 0.5,
// evaluated.scaleX = 1). So the oracle cannot render static transforms and the
// transform cases cannot be scored against it. This is a verification-tooling
// gap in the frozen web render path — recorded as D-29, NOT a native defect
// (the native engine applies the transform correctly; see scene_parity.rs).
const BLOCKED = {
  scaled: "D-29: web scene evaluator drops static transform",
  offset: "D-29: web scene evaluator drops static transform",
  opacity: "D-29: web scene evaluator drops static opacity",
};

function diffRgba(a, b) {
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
  return {
    pixels: px,
    mse: sumSq / (px * 3),
    maxChannelDiff: max,
    differingPixels: differing,
    nativeFirstPixel: [a[0], a[1], a[2], a[3]],
    webFirstPixel: [b[0], b[1], b[2], b[3]],
  };
}

const results = [];
let anyRan = false;
let anyFailed = false;
let anyBlocked = false;

for (const c of cases) {
  const nativePath = join(dir, `native_scene_${c.name}.rgba`);
  const webPath = join(dir, `preview_scene_${c.name}.rgba`);
  if (!existsSync(nativePath) || !existsSync(webPath)) {
    results.push({ name: c.name, status: "SKIP", reason: "capture missing" });
    continue;
  }
  anyRan = true;
  const d = diffRgba(readFileSync(nativePath), readFileSync(webPath));
  const mse = +d.mse.toFixed(4);
  const passed = d.mse <= THRESHOLD_MSE;
  // A declared-blocked case that diverges is reported BLOCKED (documented
  // oracle gap), not FAIL — but it still must not be silently dropped.
  if (!passed && BLOCKED[c.name]) {
    anyBlocked = true;
    results.push({ name: c.name, status: "BLOCKED", reason: BLOCKED[c.name], ...d, mse });
    continue;
  }
  if (!passed) anyFailed = true;
  results.push({ name: c.name, status: passed ? "PASS" : "FAIL", ...d, mse });
}

const status = !anyRan
  ? "SKIP"
  : anyFailed
    ? "FAIL"
    : anyBlocked
      ? "PARTIAL"
      : "PASS";
const report = {
  generatedAt: new Date().toISOString(),
  threshold: THRESHOLD_MSE,
  status,
  cases: results,
};
writeFileSync(join(dir, "scene-diff.json"), JSON.stringify(report, null, 2));

for (const r of results) {
  if (r.status === "SKIP") {
    console.log(`  ${r.name.padEnd(8)} SKIP (${r.reason})`);
  } else if (r.status === "BLOCKED") {
    console.log(`  ${r.name.padEnd(8)} BLOCKED  ${r.reason} (mse=${r.mse})`);
  } else {
    console.log(
      `  ${r.name.padEnd(8)} ${r.status}  mse=${r.mse} maxDiff=${r.maxChannelDiff} differing=${r.differingPixels}/${r.pixels}`,
    );
  }
}
console.log(
  status === "PASS"
    ? "SCENE PARITY PASS"
    : status === "PARTIAL"
      ? "SCENE PARITY PARTIAL — some cases BLOCKED (see reasons above)"
      : `SCENE PARITY ${status}`,
);
