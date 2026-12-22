/**
 * verify/timeline-parity.mjs — Executing TS <-> Rust reducer parity harness (Volume A AC-A1).
 *
 * Runs scripted timeline operations across all 8 broadcast frame rates through
 * both TypeScript `EngineStore` and Rust `octavius-app` (`parity_runner` example),
 * then compares canonicalized project JSON after every operation.
 *
 * Usage:
 *   node --import tsx verify/timeline-parity.mjs
 */

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(HERE, "..");
const require = createRequire(import.meta.url);

const engineCorePath = path.join(
  REPO_ROOT,
  "apps/editor-ui/src/features/editor/engine/engine-core/index.ts",
);
const { EngineStore, createEmptyProject } = await import(
  new URL(`file:///${engineCorePath.replace(/\\/g, "/")}`).href
);

// Explicit field comparison policy (PA-08). Every entry states WHY it is normalized.
// - ignore_with_reason: runtime-only value, proved to have no Rust representation.
// - normalize_default: omitted and explicit-default forms are semantically equal.
const FIELD_POLICY = new Map([
  ["sceneMoveableRef", { kind: "ignore_with_reason", reason: "live UI object; TS-only SET_SCENE_MOVEABLE_REF; no Rust representation (asserted below)" }],
  ["appliedEffects", { kind: "normalize_default", default: [] }],
  ["markers", { kind: "normalize_default", default: [] }],
  ["guides", { kind: "normalize_default", default: [] }],
  ["keyframes", { kind: "normalize_default", default: [] }],
  ["effectIds", { kind: "normalize_default", default: [] }],
  ["keyframeIds", { kind: "normalize_default", default: [] }],
  ["solo", { kind: "normalize_default", default: false }],
]);

function isDefaultValue(policy, val) {
  if (policy.kind !== "normalize_default") return false;
  return Array.isArray(policy.default) ? Array.isArray(val) && val.length === 0 : val === policy.default;
}

function canonicalize(v) {
  if (v === null || typeof v !== "object") {
    if (typeof v === "number" && Object.is(v, -0)) return 0;
    return v;
  }
  if (Array.isArray(v)) return v.map(canonicalize);
  const out = {};
  for (const k of Object.keys(v).sort()) {
    const policy = FIELD_POLICY.get(k);
    if (policy && policy.kind === "ignore_with_reason") continue;
    const val = v[k];
    if (val === undefined || val === null) continue;
    if (policy && isDefaultValue(policy, val)) continue;
    out[k] = canonicalize(val);
  }
  return out;
}

function buildScriptForRate(fps, trackId) {
  const defaultTransform = { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 };
  const clipA = {
    id: "c1",
    trackId,
    type: "video",
    name: "Clip 1",
    display: { from: 0, to: 4000 },
    trim: { from: 0, to: 4000 },
    details: { opacity: 100 },
    transform: { ...defaultTransform },
    sourceDuration: 10,
  };
  const clipB = {
    id: "c2",
    trackId,
    type: "video",
    name: "Clip 2",
    display: { from: 4000, to: 8000 },
    trim: { from: 0, to: 4000 },
    details: { opacity: 100 },
    transform: { ...defaultTransform },
    sourceDuration: 10,
  };
  return [
    { type: "SET_FPS", payload: { fps } },
    { type: "SET_PROJECT_NAME", payload: { name: `Parity-${fps}` } },
    { type: "ADD_CLIP", payload: { clip: clipA, trackId } },
    { type: "ADD_CLIP", payload: { clip: clipB, trackId } },
    { type: "MOVE_CLIP", payload: { clipId: "c2", newStart: 4500 } },
    { type: "TRIM_CLIP_EDGE", payload: { clipId: "c1", edge: "right", newTrim: { from: 0, to: 3500 }, ripple: false } },
    { type: "UPDATE_CLIP", payload: { clipId: "c2", details: { opacity: 80 } } },
    { type: "SET_KEYFRAME_TRACK", payload: { clipId: "c2", property: "opacity", track: { property: "opacity", defaultValue: 100, keyframes: [{ id: "k1", time: 0, value: 100, interpolation: "linear" }, { id: "k2", time: 1000, value: 50, interpolation: "ease-in-out" }] } } },
    { type: "UPDATE_TRACK", payload: { trackId, solo: true } },
    { type: "TRIM_CLIP_EDGE", payload: { clipId: "c1", edge: "right", newTrim: { from: 0, to: 3000 }, ripple: true } },
    { type: "RIPPLE_DELETE", payload: { regions: [{ from: 3000, to: 3500 }], scope: { mode: "all-unlocked" }, preserveLinkedSync: true } },
    { type: "SPLIT_CLIP", payload: { clipId: "c1", splitTimeMs: 1500 } },
    { type: "LINK_CLIPS", payload: { clipIds: ["c1", "c2"] } },
    { type: "UNLINK_CLIPS", payload: { clipIds: ["c1", "c2"] } },
    { type: "REMOVE_KEYFRAME_TRACK", payload: { clipId: "c2", property: "opacity" } },
    { type: "DELETE_CLIP", payload: { clipIds: ["c2"] } },
    { type: "UNDO" },
    { type: "REDO" },
  ];
}

function runTs(initial, commands) {
  const store = new EngineStore(structuredClone(initial));
  const steps = [];
  let previous = canonicalize(remapDynamicIds(store.getState()));
  for (const cmd of commands) {
    if (cmd.type === "UNDO") {
      store.undo();
    } else if (cmd.type === "REDO") {
      store.redo();
    } else {
      store.dispatch(cmd);
    }
    const project = canonicalize(remapDynamicIds(store.getState()));
    steps.push({
      project,
      changed: JSON.stringify(project) !== JSON.stringify(previous),
      canUndo: store.canUndo,
      canRedo: store.canRedo,
    });
    previous = project;
  }
  return steps;
}

function runRust(initial, commands) {
  const payload = JSON.stringify({ initial, commands });
  const res = spawnSync(
    "cargo",
    ["run", "-q", "--manifest-path", "rust/engine/Cargo.toml", "-p", "octavius-app", "--example", "parity_runner"],
    { cwd: REPO_ROOT, input: payload, encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
  );
  if (res.status !== 0) {
    throw new Error(`Rust parity_runner failed (${res.status}):\n${res.stderr}`);
  }
  return JSON.parse(res.stdout).steps.map((s) => ({
    applied: s.applied,
    historyDepth: s.historyDepth,
    project: canonicalize(remapDynamicIds(s.project)),
  }));
}

function remapDynamicIds(proj) {
  // Normalize randomly minted split clip IDs and linkGroupIds by track order so
  // TS nanoid() and Rust Uuid::new_v4() compare equal when structure/geometry match.
  const out = structuredClone(proj);
  const clipMap = new Map();
  let nextClip = 0;
  const groupMap = new Map();
  let nextGroup = 0;
  for (const tid of Object.keys(out.tracks || {}).sort()) {
    const t = out.tracks[tid];
    for (const cid of t.clipIds || []) {
      if (!clipMap.has(cid)) {
        clipMap.set(cid, (cid === "c1" || cid === "c2") ? cid : `__split_${nextClip++}`);
      }
    }
    t.clipIds = (t.clipIds || []).map((cid) => clipMap.get(cid) || cid);
  }
  const newClips = {};
  for (const [cid, clip] of Object.entries(out.clips || {})) {
    const mappedId = clipMap.get(cid) || cid;
    const copy = { ...clip, id: mappedId };
    if (copy.linkGroupId) {
      if (!groupMap.has(copy.linkGroupId)) {
        groupMap.set(copy.linkGroupId, `__link_${nextGroup++}`);
      }
      copy.linkGroupId = groupMap.get(copy.linkGroupId);
    }
    newClips[mappedId] = copy;
  }
  out.clips = newClips;
  if (out.ui && Array.isArray(out.ui.selection)) {
    out.ui.selection = out.ui.selection.map((cid) => clipMap.get(cid) || cid);
  }
  return out;
}

function findFirstDiff(a, b, p = "$") {
  if (a === b) return null;
  if (typeof a !== typeof b || a === null || b === null || typeof a !== "object") {
    return `${p}: TS=${JSON.stringify(a)} vs Rust=${JSON.stringify(b)}`;
  }
  if (Array.isArray(a) !== Array.isArray(b)) {
    return `${p}: array mismatch`;
  }
  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
  for (const k of [...keys].sort()) {
    const d = findFirstDiff(a[k], b[k], `${p}.${k}`);
    if (d) return d;
  }
  return null;
}

const nonCanonicalCommits = [];

function assertOutcomeParity(cmd, ts, rust, step, previousRust, fps) {
  // W1-B: a committed Rust operation must be observable in the TS mirror when
  // it changes the canonical project. A commit that changes only metadata,
  // history or revision need not change the canonical projection.
  const rustChanged = previousRust
    ? JSON.stringify(rust.project) !== JSON.stringify(previousRust.project)
    : null;
  if (!rust.applied) {
    assert.equal(ts.changed, false, `declined Rust command must not change TS state at fps=${fps} step=${step} (${cmd.type})`);
    return;
  }
  if (rustChanged === true) {
    assert.ok(ts.changed, `committed Rust change must be visible in TS at fps=${fps} step=${step} (${cmd.type})`);
  } else if (rustChanged === false) {
    // Committed with no canonical change - recorded for investigation, not hidden.
    nonCanonicalCommits.push(`${cmd.type}@${fps}`);
  }
  if (cmd.type === "UNDO") {
    assert.ok(ts.canRedo, "undo must enable redo");
    assert.ok(previousRust && rust.historyDepth <= previousRust.historyDepth, "undo must not increase Rust history depth");
  } else if (cmd.type === "REDO") {
    assert.ok(previousRust && rust.historyDepth >= previousRust.historyDepth, "redo must not decrease Rust history depth");
  } else if (previousRust) {
    assert.ok(ts.canUndo, "a committed command must leave TS history available");
  }
}

const RATES = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60];
let totalChecks = 0;

for (const fps of RATES) {
  const initial = createEmptyProject({ name: "ParityProject" });
  const videoTrack = Object.values(initial.tracks).find((t) => t.type === "video");
  assert.ok(videoTrack, "initial project must have a video track");
  const commands = buildScriptForRate(fps, videoTrack.id);
  const tsSteps = runTs(initial, commands);
  const rustSteps = runRust(initial, commands);
  assert.equal(tsSteps.length, rustSteps.length);
  for (let i = 0; i < commands.length; i++) {
    const diff = findFirstDiff(tsSteps[i].project, rustSteps[i].project);
    if (diff) {
      throw new Error(`Parity divergence at fps=${fps} step=${i} (${commands[i].type}): ${diff}`);
    }
    assertOutcomeParity(commands[i], tsSteps[i], rustSteps[i], i, i > 0 ? rustSteps[i - 1] : null, fps);
    totalChecks++;
  }
  // W1-B negative control: a declined Rust command must not be paired with a
  // TS state change. Synthetic inputs make the control independent of the fixture.
  assert.throws(
    () =>
      assertOutcomeParity(
        { type: "MOVE_CLIP" },
        { changed: true, canUndo: true, canRedo: false },
        { applied: false, historyDepth: 1, project: {} },
        0,
        { project: {}, historyDepth: 0 },
        fps,
      ),
    /declined Rust command must not change/,
    "negative control: a declined Rust command with a TS change must be detected",
  );
}

if (nonCanonicalCommits.length > 0) {
  console.log(
    `NOTE: ${nonCanonicalCommits.length} committed step(s) with no canonical project change (recorded for investigation): ${nonCanonicalCommits.slice(0, 6).join(", ")}`,
  );
}

// G6 negative control: deliberately injected divergence must be detected.
const negDiff = findFirstDiff({ a: 1 }, { a: 2 });
assert.ok(negDiff, "negative control must detect divergence");

// ---------------------------------------------------------------------------
// Identity / receipt scenario (fenced mode): PA-01, PA-02, PA-04, PA-05,
// PA-06, PA-07, PA-10 subset. The state-parity loop above is unchanged.
// ---------------------------------------------------------------------------
function runRustFenced(initial, commands) {
  const payload = JSON.stringify({ initial, commands, mode: "fenced" });
  const res = spawnSync(
    "cargo",
    ["run", "-q", "--manifest-path", "rust/engine/Cargo.toml", "-p", "octavius-app", "--example", "parity_runner"],
    { cwd: REPO_ROOT, input: payload, encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
  );
  if (res.status !== 0) {
    throw new Error(`Rust parity_runner (fenced) failed (${res.status}):\n${res.stderr}`);
  }
  return JSON.parse(res.stdout).steps;
}

function identityScenario() {
  const initial = createEmptyProject({ name: "IdentityProject" });
  const videoTrack = Object.values(initial.tracks).find((t) => t.type === "video");
  assert.ok(videoTrack, "identity scenario needs a video track");
  const clip = {
    id: "c1",
    trackId: videoTrack.id,
    type: "video",
    name: "Identity Clip",
    display: { from: 0, to: 4000 },
    trim: { from: 0, to: 4000 },
    details: { opacity: 100 },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    sourceDuration: 10,
  };

  const pre = runRustFenced(initial, [
    { type: "ADD_CLIP", payload: { clip, trackId: videoTrack.id } },
    {
      type: "SPLIT_CLIP",
      payload: {
        clipId: "c1",
        splitTimeMs: 1500,
        temporaryIds: { left: "tmp-left-1", right: "tmp-right-1" },
      },
    },
  ]);
  const split = pre[1];
  assert.ok(split.receipt, "split must return a receipt");
  assert.equal(split.receipt.outcome, "committed", "split must commit");
  assert.ok(split.receipt.result, "a committed receipt must carry a result fence");
  assert.equal(split.receipt.base.revision + 1, split.receipt.result.revision, "revision must advance by exactly 1");

  const mappings = split.receipt.idMappings || [];
  assert.ok(mappings.length >= 2, `split must map every minted piece, got ${mappings.length}`);
  for (const m of mappings) {
    assert.equal(m.entityKind, "clip", "split mappings are clip identities");
    assert.ok(split.project.clips[m.authoritativeId], `authoritative id ${m.authoritativeId} must exist`);
  }
  assert.deepEqual(
    mappings.map((m) => m.temporaryId).sort(),
    ["tmp-left-1", "tmp-right-1"],
    "receipt must name the client temporary ids",
  );

  // PA-06: identity survives the real save/reload boundary (production APIs).
  const persisted = pre[pre.length - 1];
  assert.ok(persisted.persistedProject, "fenced run must include a persistence round-trip step");
  assert.ok(persisted.persistedBytes > 0, "the saved project must contain bytes");
  for (const m of mappings) {
    assert.ok(
      persisted.persistedProject.clips[m.authoritativeId],
      `identity ${m.authoritativeId} must survive save + reload`,
    );
    const owner = Object.values(persisted.persistedProject.tracks).find((t) =>
      (t.clipIds || []).includes(m.authoritativeId),
    );
    assert.ok(owner, `reloaded track must reference ${m.authoritativeId}`);
  }

  const mapped = mappings[0].authoritativeId;
  const rest = runRustFenced(split.project, [
    { type: "MOVE_CLIP", payload: { clipId: mapped, newStart: 2500 } },
    { type: "DELETE_CLIP", payload: { clipIds: [mapped] } },
    { type: "UNDO" },
    { type: "REDO" },
  ]);
  assert.ok(rest[0].receipt && rest[0].receipt.outcome === "committed", "move must commit");
  assert.ok(!rest[1].project.clips[mapped], "delete must remove the mapped clip");
  assert.ok(rest[2].project.clips[mapped], "undo must restore the mapped clip");
  assert.ok(!rest[3].project.clips[mapped], "redo must re-apply the delete");
  assert.ok(rest[2].undoFence, "undo must report its fence");

  // PA-10: history depth follows the documented undo model.
  assert.equal(rest[1].historyDepth, rest[0].historyDepth + 1, "delete must add one history entry");
  assert.equal(rest[2].historyDepth, rest[0].historyDepth, "undo must pop one entry");
  assert.equal(rest[3].historyDepth, rest[1].historyDepth, "redo must restore one entry");

  // PA-03 / PA-10: an unknown-id delete is declined without any mutation.
  const beforeDecline = rest[3].project;
  const declined = runRustFenced(beforeDecline, [
    { type: "DELETE_CLIP", payload: { clipIds: ["does-not-exist"] } },
  ]);
  assert.equal(declined[0].applied, false, "unknown-id delete must not apply");
  assert.ok(
    !declined[0].receipt || declined[0].receipt.outcome !== "committed",
    "unknown-id delete must not report a committed receipt",
  );
  assert.equal(
    findFirstDiff(canonicalize(declined[0].project), canonicalize(beforeDecline)),
    null,
    "unknown-id delete must not mutate the project",
  );

  // Hydration: a fresh TS store built from the Rust project can address the
  // Rust-minted id and follows the same states.
  const ts = new EngineStore(structuredClone(split.project));
  ts.dispatch({ type: "MOVE_CLIP", payload: { clipId: mapped, newStart: 2500 } });
  assert.equal(findFirstDiff(canonicalize(ts.getState()), canonicalize(rest[0].project)), null, "hydrated move mismatch");
  ts.dispatch({ type: "DELETE_CLIP", payload: { clipIds: [mapped] } });
  assert.equal(findFirstDiff(canonicalize(ts.getState()), canonicalize(rest[1].project)), null, "hydrated delete mismatch");
  ts.undo();
  assert.equal(findFirstDiff(canonicalize(ts.getState()), canonicalize(rest[2].project)), null, "hydrated undo mismatch");
  ts.redo();
  assert.equal(findFirstDiff(canonicalize(ts.getState()), canonicalize(rest[3].project)), null, "hydrated redo mismatch");

  console.log(`PASS: identity scenario - ${mappings.length} mappings valid, revisions monotonic, hydration + undo/redo matched`);
}

identityScenario();

// PA-08: comparator policy self-test - every normalization must be deliberate.
function fieldPolicySelfTest() {
  // ignore_with_reason must be backed by absence from the Rust model, proved now.
  const rustSrc = path.join(REPO_ROOT, "rust/engine/crates/octavius-core/src");
  const rustFiles = fs.readdirSync(rustSrc, { recursive: true }).filter((f) => String(f).endsWith(".rs"));
  for (const [field, policy] of FIELD_POLICY) {
    if (policy.kind !== "ignore_with_reason") continue;
    const snake = field.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`);
    for (const f of rustFiles) {
      const text = fs.readFileSync(path.join(rustSrc, String(f)), "utf8");
      assert.ok(
        !text.includes(snake),
        `${field} is ignored as runtime-only, but ${snake} exists in ${f} - the policy is invalid`,
      );
    }
  }
  // normalize_default must be proven equivalent AND must not hide a meaningful value.
  assert.equal(findFirstDiff(canonicalize({ solo: false }), canonicalize({})), null, "solo=false equals omitted");
  assert.ok(findFirstDiff(canonicalize({ solo: true }), canonicalize({ solo: false })), "solo true vs false must be detected");
  assert.equal(findFirstDiff(canonicalize({ appliedEffects: [] }), canonicalize({})), null, "empty array equals omitted");
  assert.ok(
    findFirstDiff(canonicalize({ appliedEffects: ["e1"] }), canonicalize({ appliedEffects: [] })),
    "non-empty vs empty must be detected",
  );
  assert.equal(
    findFirstDiff(canonicalize({ sceneMoveableRef: "a" }), canonicalize({ sceneMoveableRef: "b" })),
    null,
    "runtime-only field is ignored",
  );
  console.log(
    `PASS: field policy self-test - ${FIELD_POLICY.size} fields governed; runtime-only proved absent from Rust; defaults proven; meaningful values detected`,
  );
}
fieldPolicySelfTest();

console.log(`PASS: timeline-parity verified ${totalChecks} operations across ${RATES.length} rates (0 diffs, negative control active).`);
