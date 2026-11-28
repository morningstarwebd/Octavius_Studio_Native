import assert from "node:assert/strict";
import test from "node:test";

import {
  CREATIVE_LOOK_OPTIONS,
  LUMETRI_DEFAULTS,
  createLumetriColorParams,
} from "../src/features/editor/engine/lumetri-types/model";

test("Creative Look canonical parameters survive project serialization", () => {
  const params = createLumetriColorParams();
  const defaults = params.creative as {
    look: string;
    intensity: number;
    enabled: boolean;
    colorSpace: string;
  };
  assert.equal(defaults.look, "none");
  assert.equal(defaults.intensity, 100);
  assert.equal(defaults.enabled, true);
  assert.equal(defaults.colorSpace, "Rec.709");

  for (const option of CREATIVE_LOOK_OPTIONS) {
    params.creative.look = option.value;
    params.creative.intensity = 25;
    params.creative.enabled = true;
    params.creative.colorSpace = "p3-d65";
    const restored = JSON.parse(JSON.stringify(params));
    assert.equal(restored.creative.look, option.value, `round trip ${option.value}`);
    assert.equal(restored.creative.intensity, 25);
    assert.equal(restored.creative.enabled, true);
    assert.equal(restored.creative.colorSpace, "p3-d65");
  }
});

test("Creative Look defaults remain the single source for new effects", () => {
  const a = createLumetriColorParams();
  const b = createLumetriColorParams();
  a.creative.look = "cinematic";
  assert.equal(b.creative.look, LUMETRI_DEFAULTS.creative.look);
  assert.notEqual(a.creative.look, b.creative.look, "defaults must be deep-copied");
});
