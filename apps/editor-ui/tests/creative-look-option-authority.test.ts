import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  CREATIVE_LOOK_OPTIONS,
  LUMETRI_DEFAULTS,
} from "../src/features/editor/engine/lumetri-types/model";
import { LUMETRI_COLOR } from "../src/features/editor/data/video-effects/categories/color";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const REGISTRY = path.join(
  ROOT,
  "rust/engine/crates/octavius-core/src/lumetri_registry.rs"
);
const PANEL = path.join(
  ROOT,
  "apps/editor-ui/src/features/editor/panels/components/lumetri-color/creative-section.tsx"
);
const LUT_TOOL = path.join(
  ROOT,
  "apps/editor-ui/src/features/editor/panels/color-workspace/lut-tool.tsx"
);

test("Creative Look has one canonical option authority across panel, effect rack and generated registry", () => {
  const rack = LUMETRI_COLOR.controls.find(
    (c: { key: string }) => c.key === "creative.look"
  ) as { options: unknown[] } | undefined;
  assert.ok(rack, "generic effect rack must expose the Creative Look control");
  assert.deepEqual(
    rack.options,
    CREATIVE_LOOK_OPTIONS,
    "effect rack must reuse the canonical option list, not a stale copy"
  );

  const panel = fs.readFileSync(PANEL, "utf8");
  assert.match(panel, /CREATIVE_LOOK_OPTIONS\.map/, "panel must map the authority");
  assert.doesNotMatch(
    panel,
    /<option\s+value="(cinematic|vintage|bw|film|warm|cool|high-contrast|faded)"/,
    "panel must not keep hardcoded look options"
  );

  const lutTool = fs.readFileSync(LUT_TOOL, "utf8");
  assert.match(lutTool, /CREATIVE_LOOK_OPTIONS\.map/, "LUT tool must map the authority");
  assert.equal(
    (lutTool.match(/<option value="none">None<\/option>/g) || []).length,
    1,
    "the creative select must not re-add a None already supplied by the authority"
  );

  const rs = fs.readFileSync(REGISTRY, "utf8");
  const raw = /LUMETRI_CREATIVE_LOOK_OPTIONS_JSON: &str = r##"(.*?)"##/.exec(rs);
  assert.ok(raw, "generated registry must contain the look option JSON");
  assert.deepEqual(
    JSON.parse(raw[1]),
    CREATIVE_LOOK_OPTIONS,
    "generated Rust registry must be byte-equivalent to the TS authority"
  );
  const count = /LUMETRI_CREATIVE_LOOK_OPTION_COUNT: usize = (\d+)/.exec(rs);
  assert.equal(Number(count?.[1]), CREATIVE_LOOK_OPTIONS.length);
});

test("Creative Look identities are semantic, stable and not index-based", () => {
  const values = CREATIVE_LOOK_OPTIONS.map((o) => o.value);
  assert.deepEqual(values, [
    "none",
    "cinematic",
    "vintage",
    "bw",
    "vibrant",
    "muted",
    "film",
    "warm",
    "cool",
    "high-contrast",
    "faded",
  ]);
  for (const v of values) {
    assert.match(v, /^[a-z][a-z0-9-]*$/, `${v} must be a semantic id, not a number`);
  }
  assert.equal(new Set(values).size, values.length, "look ids must be unique");

  // Donor provenance is semantic too, and is deliberately NOT aligned to array
  // position: index 1 (cinematic) has no donor equivalent even though donor
  // choice index 1 is teal_orange.
  const mapping = CREATIVE_LOOK_OPTIONS.map((o) => [o.value, o.donor]);
  assert.deepEqual(mapping, [
    ["none", "none"],
    ["cinematic", null],
    ["vintage", null],
    ["bw", "monochrome"],
    ["vibrant", null],
    ["muted", null],
    ["film", "warm_film"],
    ["warm", "golden_hour"],
    ["cool", "cool_blue"],
    ["high-contrast", null],
    ["faded", "faded_matte"],
  ]);
  for (const [, donor] of mapping) {
    if (donor !== null) {
      assert.match(donor, /^[a-z][a-z0-9_]*$/, "donor id must be semantic, not numeric");
    }
  }
  const donors = mapping.map(([, d]) => d).filter((d) => d !== null);
  assert.equal(new Set(donors).size, donors.length, "donor mappings must not collide");
  assert.ok(!donors.includes("teal_orange"), "teal_orange has no Octavius equivalent");
  assert.ok(!donors.includes("bleach_bypass"), "bleach_bypass has no Octavius equivalent");
  assert.ok(!donors.includes("night"), "night has no Octavius equivalent");
});

test("Creative Look parameter contract keeps the approved defaults and 0-100 scale", () => {
  const creative = LUMETRI_DEFAULTS.creative as {
    look: string;
    intensity: number;
    enabled: boolean;
    colorSpace: string;
  };
  assert.equal(creative.look, "none");
  assert.equal(creative.intensity, 100);
  assert.equal(creative.enabled, true);
  assert.equal(creative.colorSpace, "Rec.709");

  const rs = fs.readFileSync(REGISTRY, "utf8");
  const clampsRaw = /LUMETRI_CLAMPS_JSON: &str = r##"(.*?)"##/.exec(rs);
  assert.ok(clampsRaw, "generated registry must contain clamp bounds");
  const intensity = JSON.parse(clampsRaw[1]).find(
    (c: { path: string }) => c.path === "creative.intensity"
  );
  assert.deepEqual(intensity, { path: "creative.intensity", min: 0, max: 100 });
  const count = /LUMETRI_CLAMP_COUNT: usize = (\d+)/.exec(rs);
  assert.equal(
    Number(count?.[1]),
    JSON.parse(clampsRaw[1]).length,
    "generated clamp count must match the generated clamp data"
  );
});
