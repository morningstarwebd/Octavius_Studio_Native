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

const RUNTIME_ONLY_FIELDS = new Set(["sceneMoveableRef"]);
const OMIT_IF_EMPTY_ARRAY_FIELDS = new Set(["appliedEffects", "markers", "guides", "keyframes", "effectIds", "keyframeIds"]);
const OMIT_IF_FALSE_FIELDS = new Set(["solo"]);

function canonicalize(v) {
  if (v === null || typeof v !== "object") {
    if (typeof v === "number" && Object.is(v, -0)) return 0;
    return v;
  }
  if (Array.isArray(v)) return v.map(canonicalize);
  const out = {};
  for (const k of Object.keys(v).sort()) {
    if (RUNTIME_ONLY_FIELDS.has(k)) continue;
    const val = v[k];
    if (val === undefined || val === null) continue;
    if (OMIT_IF_EMPTY_ARRAY_FIELDS.has(k) && Array.isArray(val) && val.length === 0) continue;
    if (OMIT_IF_FALSE_FIELDS.has(k) && val === false) continue;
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
    { type: "UPDATE_CLIP", payload: { clipId: "c2", patch: { details: { opacity: 80 } } } },
    { type: "SET_KEYFRAME_TRACK", payload: { clipId: "c2", property: "opacity", track: { property: "opacity", defaultValue: 100, keyframes: [{ id: "k1", time: 0, value: 100, interpolation: "linear" }, { id: "k2", time: 1000, value: 50, interpolation: "ease-in-out" }] } } },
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
  for (const cmd of commands) {
    if (cmd.type === "UNDO") {
      store.undo();
    } else if (cmd.type === "REDO") {
      store.redo();
    } else {
      store.dispatch(cmd);
    }
    steps.push({
      project: canonicalize(remapDynamicIds(store.getState())),
    });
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
    totalChecks++;
  }
}

// G6 negative control: deliberately injected divergence must be detected.
const negDiff = findFirstDiff({ a: 1 }, { a: 2 });
assert.ok(negDiff, "negative control must detect divergence");

console.log(`PASS: timeline-parity verified ${totalChecks} operations across ${RATES.length} rates (0 diffs, negative control active).`);
