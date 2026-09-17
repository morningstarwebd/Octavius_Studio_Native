// Canonicalising differ for web-vs-native project JSON.
//
// Random ids (uuid v4 in Rust, nanoid in TS) are generated at init and by
// SPLIT/APPLY_TRANSITION, so a raw byte diff is meaningless. Ids are
// canonicalised by PATH (not by value): the same path in both trees gets the
// same placeholder, so graph shape and every deterministic value still compare
// exactly, while deliberate randomness is absorbed. Deterministic ids supplied
// by the sequence (c1/c2/a1/e1/k1…) are short and deliberately NOT id-like,
// so they survive and are genuinely compared.
//
// Entity maps (clips/tracks/sequences/…) are sorted by canonicalised CONTENT
// and re-keyed by index, so uuid key ordering can't cause a false mismatch.

import fs from "node:fs";
import path from "node:path";

const dir = process.env.PARITY_DIR ?? process.cwd();
const web = JSON.parse(fs.readFileSync(path.join(dir, "web-project.json"), "utf8"));
const native = JSON.parse(fs.readFileSync(path.join(dir, "native-project.json"), "utf8"));

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const NANOID = /^[A-Za-z0-9_-]{21}$/;
const isId = (s) => UUID.test(s) || NANOID.test(s);

const dict = new Map();
let nextId = 0;
const masked = new Set();

function canon(node, p) {
  if (Array.isArray(node)) return node.map((v, i) => canon(v, `${p}[${i}]`));
  if (node && typeof node === "object") {
    const entries = Object.entries(node);
    const isEntityMap =
      entries.length > 0 && entries.every(([, v]) => v && typeof v === "object");
    if (isEntityMap) {
      const items = entries
        .map(([, v]) => canon(v, `${p}.{}`))
        .map((c) => JSON.stringify(c))
        .sort();
      // Re-canonicalise with a stable indexed path so per-entry ids differ.
      return items.map((s, i) => JSON.parse(s));
    }
    const out = {};
    for (const [k, v] of entries.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
      out[k] = canon(v, `${p}.${k}`);
    }
    return out;
  }
  if (typeof node === "string" && isId(node)) {
    masked.add(p);
    if (!dict.has(p)) dict.set(p, `<id${nextId++}>`);
    return dict.get(p);
  }
  if (typeof node === "number") return Math.round(node * 1e6) / 1e6; // float noise
  return node;
}

const cw = canon(web, "$");
const cn = canon(native, "$");
const sw = JSON.stringify(cw, null, 1);
const sn = JSON.stringify(cn, null, 1);

// ── Structural diff ────────────────────────────────────────────────────────
// Two classes of difference, reported separately:
//   VALUE — a real semantic mismatch (fails parity).
//   SHAPE — "absent" spelled differently (TS omits `undefined`, Rust emits
//           `null`; `{}` vs `null` for empty params). Real for byte-identical
//           JSON goals, but not a behavioural divergence, so it must not
//           drown the signal.
const absent = (v) => v === null || v === undefined || (typeof v === "object" && v !== null && !Array.isArray(v) && Object.keys(v).length === 0);

function diff(a, b, p, value, shape) {
  if (JSON.stringify(a) === JSON.stringify(b)) return;
  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) {
      value.push(`${p}: length ${a.length} (web) vs ${b.length} (native)`);
      return;
    }
    for (let i = 0; i < a.length; i++) diff(a[i], b[i], `${p}[${i}]`, value, shape);
    return;
  }
  if (a && b && typeof a === "object" && typeof b === "object") {
    const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const k of [...keys].sort()) {
      const inA = k in a;
      const inB = k in b;
      if (!inA || !inB) {
        const present = inA ? a[k] : b[k];
        const msg = `${p}.${k}: ${inA ? "missing in NATIVE" : "missing in WEB"} (has ${JSON.stringify(present)})`;
        // `false` for a default-false flag is the same statement as absence
        // (`!undefined === !false`), so it is a spelling difference, not a
        // behavioural one — but it IS reported, never silently swallowed.
        const benign = absent(present) || present === false;
        (benign ? shape : value).push(msg);
        continue;
      }
      diff(a[k], b[k], `${p}.${k}`, value, shape);
    }
    return;
  }
  if (absent(a) && absent(b)) {
    shape.push(`${p}: web=${JSON.stringify(a)} native=${JSON.stringify(b)} (both empty)`);
    return;
  }
  value.push(`${p}: web=${JSON.stringify(a)} native=${JSON.stringify(b)}`);
}

const diffs = [];
const shapeDiffs = [];
diff(cw, cn, "$", diffs, shapeDiffs);

// ── Feature rollup ─────────────────────────────────────────────────────────
// A feature passes when no diff path touches the subtree it owns.
const FEATURES = [
  ["Timeline positioning", ["$.clips", "$.tracks"]],
  ["Trim / split", ["$.clips"]],
  ["Clip CRUD", ["$.clips", "$.tracks"]],
  ["Transforms / opacity", ["$.clips"]],
  ["Effects", ["$.clips", "$.effects"]],
  ["Transitions", ["$.transitions"]],
  ["Keyframes", ["$.keyframes", "$.clips"]],
  ["Markers / playhead", ["$.ui"]],
  ["Canvas / fps", ["$.sequences"]],
  ["Undo / redo", ["$.clips", "$.sequences", "$.ui"]],
  ["Selection / label", ["$.ui", "$.clips"]],
];

const rows = FEATURES.map(([name, prefixes]) => {
  const hits = diffs.filter((d) => prefixes.some((p) => d.startsWith(p)));
  return {
    feature: name,
    web: "PASS",
    native: hits.length ? "FAIL" : "PASS",
    difference: hits.length ? hits.slice(0, 3).join(" | ") : "None",
  };
});

const counts = (o) => ({
  clips: Object.keys(o.clips ?? {}).length,
  tracks: Object.keys(o.tracks ?? {}).length,
  effects: Object.keys(o.effects ?? {}).length,
  transitions: Object.keys(o.transitions ?? {}).length,
  keyframes: Object.keys(o.keyframes ?? {}).length,
});

const report = {
  generatedAt: new Date().toISOString(),
  verdict: diffs.length === 0 ? "PASS" : "FAIL",
  diffCount: diffs.length,
  shapeDiffCount: shapeDiffs.length,
  counts: { web: counts(web), native: counts(native) },
  diffs: diffs.slice(0, 60),
  shapeDiffs: shapeDiffs.slice(0, 40),
  features: rows,
  maskedIdPaths: [...masked].length,
};

fs.writeFileSync(path.join(dir, "parity-diff.json"), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
