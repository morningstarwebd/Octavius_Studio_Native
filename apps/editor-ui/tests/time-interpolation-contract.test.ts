import assert from "node:assert/strict";
import test from "node:test";
import {
  DEFAULT_TIME_INTERPOLATION,
  TIME_INTERPOLATION_OPTIONS,
  isKnownTimeInterpolation,
} from "../src/features/editor/panels/effect-controls/sections/time-interpolation";

test("Time Interpolation options match FilmCraft's ALL in name, label and order", () => {
  assert.deepEqual(
    TIME_INTERPOLATION_OPTIONS.map((option) => [option.value, option.label]),
    [
      ["frameSampling", "Frame Sampling"],
      ["frameBlending", "Frame Blending"],
      ["opticalFlow", "Optical Flow"],
    ],
  );
  assert.equal(DEFAULT_TIME_INTERPOLATION, "frameSampling");
  assert.equal(isKnownTimeInterpolation("opticalFlow"), true);
  assert.equal(isKnownTimeInterpolation("Optical Flow"), false, "labels are not wire values");
  assert.equal(isKnownTimeInterpolation("motionCompensated"), false);
  assert.equal(isKnownTimeInterpolation(undefined), false);
});
