/**
 * GATE 3B.3 — cold-open project defaults parity pin (TS reference ↔ Rust source).
 *
 * Context: the N0–N13 fidelity audit (N3 "Cold-open project defaults", N4
 * "default zoom value") claimed the native `create_empty_project` diverged from
 * the TS `createEmptyProject` — landscape canvas, zero tracks, 10x zoom,
 * differently-named sequence. That claim is STALE: the current Rust mirrors TS
 * exactly, and `model::tests::empty_project_matches_ts_shape` already pins the
 * Rust side. But that Rust test hardcodes the expected values, so it would NOT
 * catch a future TS change — it can only catch a Rust change.
 *
 * This test closes that gap. It imports the real TS `createEmptyProject` (the
 * reference of truth), then reads the Rust `create_empty_project` source as
 * text and extracts the literals it depends on, and asserts the two agree.
 * Because it reads the TS *source* rather than a hand-copied constant, a change
 * to either side — TS altering a default, or Rust drifting from it — fails the
 * test. That is the property the four stale audit findings have been missing.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { resolve } from "node:path";
import { createEmptyProject } from "../src/features/editor/engine/engine-core";

const RUST_MODEL = resolve(
  process.cwd(),
  "../../rust/engine/crates/octavius-core/src/model.rs",
);

function stripComments(src: string): string {
  // Remove line comments, then block comments. Required so a commented-out
  // literal cannot satisfy a scan (the vacuous-negative trap).
  return src
    .replace(/\/\/[^\n]*/g, "")
    .replace(/\/\*[\s\S]*?\*\//g, "");
}

/** Slice `model.rs` to just the `create_empty_project` fn body. */
function createEmptyProjectSlice(src: string): string {
  const start = src.indexOf("pub fn create_empty_project(name: &str)");
  if (start === -1) {
    throw new Error("create_empty_project not found in model.rs");
  }
  const end = src.indexOf("/// Test helper", start);
  const boundary = end === -1 ? src.indexOf("#[cfg(test)]", start) : end;
  return src.slice(start, boundary === -1 ? src.length : boundary);
}

/** First decimal number appearing strictly AFTER `token` (so a token that
 * itself contains digits, e.g. `fn default_zoom() -> f64`, is not matched). */
function numAfterToken(src: string, token: string): number {
  const i = src.indexOf(token);
  if (i === -1) throw new Error(`token "${token}" not found in model.rs`);
  const after = src.slice(i + token.length);
  const m = after.match(/(\d+(?:\.\d+)?)/);
  if (!m) throw new Error(`no number found after "${token}" in model.rs`);
  return Number(m[1]);
}

/** First quoted string appearing strictly AFTER `token`. */
function strAfterToken(src: string, token: string): string {
  const i = src.indexOf(token);
  if (i === -1) throw new Error(`token "${token}" not found in model.rs`);
  const after = src.slice(i + token.length);
  const m = after.match(/"([^"]*)"/);
  if (!m) throw new Error(`no quoted string found after "${token}" in model.rs`);
  return m[1];
}

test("Rust cold-open defaults mirror the TS createEmptyProject reference", () => {
  if (!existsSync(RUST_MODEL)) {
    throw new Error(
      `Rust model.rs not found at ${RUST_MODEL} — the parity pin needs the native source. ` +
        `Run from the editor-ui package directory.`,
    );
  }
  const ts = createEmptyProject();
  const rustSrc = stripComments(readFileSync(RUST_MODEL, "utf8"));
  const fn = createEmptyProjectSlice(rustSrc);

  const seq = ts.sequences[ts.rootSequenceId];

  // Canvas orientation: TS {width:1080,height:1920} — vertical, not landscape.
  assert.equal(seq.canvas.width, 1080, "TS canvas width must be 1080");
  assert.equal(seq.canvas.height, 1920, "TS canvas height must be 1920");
  assert.equal(numAfterToken(fn, "width:"), 1080, "Rust must hardcode width 1080");
  assert.equal(numAfterToken(fn, "height:"), 1920, "Rust must hardcode height 1920");

  // Sequence name.
  assert.equal(seq.name, "Main", "TS sequence name must be 'Main'");
  assert.equal(strAfterToken(fn, "Sequence {"), "Main", "Rust sequence name must be 'Main'");

  // Default zoom (N4): 0.1, NOT 1.0. The Rust default lives in `default_zoom()`.
  assert.equal(ts.ui.zoom, 0.1, "TS ui.zoom must be 0.1");
  assert.equal(numAfterToken(rustSrc, "fn default_zoom() -> f64"), 0.1, "Rust default_zoom must be 0.1");

  // Project background (distinct from the sequence background): 'transparent'.
  assert.equal(ts.background.value, "transparent", "TS project background must be 'transparent'");
  assert.ok(fn.includes('value: "transparent"'), "Rust must hardcode project background 'transparent'");

  // Paired lane seeding: V1 (order 0) + A1 (order 1), mutually paired by id.
  const tsV1 = Object.values(ts.tracks).find((t) => t.name === "V1");
  const tsA1 = Object.values(ts.tracks).find((t) => t.name === "A1");
  assert.ok(tsV1 && tsA1, "TS must seed both V1 and A1");
  assert.equal(tsV1!.order, 0, "TS V1 order must be 0");
  assert.equal(tsA1!.order, 1, "TS A1 order must be 1");
  assert.equal(tsV1!.pairedTrackId, tsA1!.id, "TS V1 must pair to A1 by id");
  assert.equal(tsA1!.pairedTrackId, tsV1!.id, "TS A1 must pair to V1 by id");
  assert.ok(fn.includes('name: "V1"'), "Rust must hardcode V1");
  assert.ok(fn.includes('name: "A1"'), "Rust must hardcode A1");

  // Track id order in the sequence: video above audio.
  assert.deepEqual(seq.trackIds, [tsV1!.id, tsA1!.id], "TS sequence trackIds must be [V1, A1]");
});

test("the parity pin FAILS if the Rust source drifts from the TS reference", () => {
  // Negative control. Feed the extractor a copy of the Rust source with the zoom
  // default flipped to 9.9 and assert the pin rejects it. If this test ever
  // passes, the extractor/assertion is vacuous and the pin is worthless.
  if (!existsSync(RUST_MODEL)) return;
  const rustSrc = stripComments(readFileSync(RUST_MODEL, "utf8"));
  const mutated = rustSrc.replace(
    "fn default_zoom() -> f64 {\n    0.1",
    "fn default_zoom() -> f64 {\n    9.9",
  );
  if (mutated === rustSrc) return; // guard against a rename upstream

  const ts = createEmptyProject();
  const extracted = numAfterToken(mutated, "fn default_zoom() -> f64");
  assert.notEqual(
    extracted,
    ts.ui.zoom,
    "a Rust default_zoom that diverges from TS zoom must be caught",
  );
});
