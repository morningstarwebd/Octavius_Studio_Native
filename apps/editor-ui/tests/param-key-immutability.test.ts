/**
 * tests/param-key-immutability.test.ts
 *
 * Lightweight guard: parameter/control keys are a compatibility contract
 * (keyframe property paths embed them). This test:
 *   1. compares every catalog control-key set against the immutable baseline;
 *   2. asserts the Rust Lumetri module schema still has exactly the six
 *      persisted module keys and that the generated defaults agree;
 *   3. rejects duplicate control keys inside one effect definition.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

import { VIDEO_EFFECTS } from "../src/features/editor/data/video-effects";
import { AUDIO_EFFECTS } from "../src/features/editor/data/audio-effects";

const BASELINE = path.join(process.cwd(), "tests", "fixtures", "naming", "effect-definition-baseline.json");
const LUMETRI_REGISTRY = path.join(
  process.cwd(), "..", "..",
  "rust/engine/crates/octavius-core/src/lumetri_registry.rs",
);

test("control-key sets match the immutable baseline", () => {
  const baseline = JSON.parse(fs.readFileSync(BASELINE, "utf8"));
  const video = Object.fromEntries(VIDEO_EFFECTS.map((d) => [d.kind, d.controls.map((c) => c.key).sort()]));
  const audio = Object.fromEntries(AUDIO_EFFECTS.map((d) => [d.kind, d.controls.map((c) => c.key).sort()]));
  assert.deepEqual({ video, audio }, baseline.paramKeys);
});

test("no effect declares a duplicate control key", () => {
  for (const def of [...VIDEO_EFFECTS, ...AUDIO_EFFECTS]) {
    const keys = def.controls.map((c) => c.key);
    assert.equal(new Set(keys).size, keys.length, `${def.kind} has duplicate control keys`);
  }
});

test("Rust Lumetri module schema is unchanged", () => {
  const rust = fs.readFileSync(LUMETRI_REGISTRY, "utf8");
  const modulesBlock = rust.match(/LUMETRI_MODULES[^=]*=\s*&?\[([\s\S]*?)\]/);
  assert.ok(modulesBlock, "LUMETRI_MODULES not found");
  const modules = [...modulesBlock[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
  assert.deepEqual(modules, [
    "mask", "basicCorrection", "creative", "curves", "colorWheelsAndMatch", "hslSecondary", "vignette",
  ]);

  const defaultsBlock = rust.match(/LUMETRI_DEFAULTS_JSON: &str = r##"([\s\S]*?)"##;/);
  assert.ok(defaultsBlock, "LUMETRI_DEFAULTS_JSON not found");
  const parsed = JSON.parse(defaultsBlock[1]);
  assert.deepEqual(Object.keys(parsed).sort(), modules.slice().sort());
});
