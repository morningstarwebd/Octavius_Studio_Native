import assert from "node:assert/strict";
import test from "node:test";
import { getOneEffectUniforms } from "../src/features/editor/render/gpu-video-wrapper/uniforms";

function effect(params: Record<string, unknown>, kind = "asc-cdl") {
  return { kind, enabled: true, params } as Parameters<typeof getOneEffectUniforms>[0];
}

const rect = { enabled: true, type: "rectangle", centerX: 5, centerY: 5, radiusX: 2, radiusY: 2, width: 4, height: 4 };
const matte = { enabled: true, type: "rectangle", matteSetId: "rotoscope-1", matteWidth: 8, matteHeight: 6 };

test("geometry effect masks still compile into the shader", () => {
  const u = getOneEffectUniforms(effect({ effectMasks: { masks: [rect] } }));
  assert.equal(u.asccdlMaskCount, 1);
  assert.deepEqual(u.asccdlMaskEnabled, [true]);
});

test("a matte stack compiles zero shader masks", () => {
  const u = getOneEffectUniforms(effect({ effectMasks: { masks: [rect, matte] } }));
  assert.equal(u.asccdlMaskCount, 0);
  assert.deepEqual(u.asccdlMaskEnabled, []);
  assert.deepEqual(u.asccdlMaskPoints, []);
});

test("a matte in the legacy cdlMasks key is also left to the DOM surface", () => {
  assert.equal(getOneEffectUniforms(effect({ cdlMasks: { masks: [rect] } })).asccdlMaskCount, 1);
  assert.equal(getOneEffectUniforms(effect({ cdlMasks: { masks: [matte] } })).asccdlMaskCount, 0);
});

test("canonical effectMasks win over the legacy key", () => {
  const u = getOneEffectUniforms(effect({ effectMasks: { masks: [rect] }, cdlMasks: { masks: [matte] } }));
  assert.equal(u.asccdlMaskCount, 1);
});
