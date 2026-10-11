import { test } from "node:test";
import assert from "node:assert/strict";

import {
  defaultTransitionParams,
  encodeTransitionParams,
  hexToRgb,
  normalizeLegacyParams,
  readBoolParam,
  readNumberParam,
  readSelectIndex,
  readStringParam,
  resolveUniformBag,
} from "../src/features/editor/transitions/params";
import { getTransitionDef } from "../src/features/editor/data/video-transitions";
import type {
  TransitionControl,
  VideoTransitionDef,
} from "../src/features/editor/data/video-transitions";

const range: TransitionControl = {
  key: "softness",
  label: "Softness",
  type: "range",
  default: 25,
  min: 0,
  max: 100,
};

const select: TransitionControl = {
  key: "direction",
  label: "Direction",
  type: "select",
  default: "from-left",
  options: [
    { label: "From Left", value: "from-left" },
    { label: "From Right", value: "from-right" },
  ],
};

const color: TransitionControl = {
  key: "dipColor",
  label: "Dip Color",
  type: "color",
  default: "#ffffff",
};

const toggle: TransitionControl = {
  key: "enabled",
  label: "Enabled",
  type: "toggle",
  default: false,
};

const def = {
  id: "t-test",
  kind: "test-kind",
  name: "Test",
  category: "dissolve",
  description: "test",
  defaultDuration: 0.5,
  controls: [range, select, color, toggle],
} as VideoTransitionDef;

test("hexToRgb decodes and degrades safely", () => {
  assert.deepEqual(hexToRgb("#ff8000"), [255, 128, 0]);
  assert.deepEqual(hexToRgb("#f80"), [255, 136, 0]);
  assert.deepEqual(hexToRgb("nope"), [0, 0, 0]);
  assert.deepEqual(hexToRgb("###"), [0, 0, 0]);
});

test("typed readers never coerce a string into a number", () => {
  assert.equal(readNumberParam({ softness: 80 }, range), 80);
  assert.equal(readNumberParam({}, range), 25);
  assert.equal(readNumberParam({ softness: "80" }, range), 25);
  assert.equal(readStringParam({ direction: "from-right" }, select), "from-right");
  assert.equal(readStringParam({}, select), "from-left");
  assert.equal(readBoolParam({ enabled: true }, toggle), true);
  assert.equal(readBoolParam({}, toggle), false);
  assert.equal(readSelectIndex({ direction: "from-right" }, select), 1);
  assert.equal(readSelectIndex({}, select), 0);
});

test("defaultTransitionParams keeps each control's authored type", () => {
  assert.deepEqual(defaultTransitionParams(def), {
    softness: 25,
    direction: "from-left",
    dipColor: "#ffffff",
    enabled: false,
  });
});

test("registry defs produce usable defaults (colors stay hex)", () => {
  const dip = getTransitionDef("dip-to-white");
  assert.ok(dip, "dip-to-white must be registered");
  assert.equal(defaultTransitionParams(dip!).dipColor, "#ffffff");
  const film = getTransitionDef("film-dissolve");
  assert.ok(film);
  assert.equal(readNumberParam({}, film!.controls[1]), 30);
});

test("encodeTransitionParams emits only finite numeric uniforms", () => {
  const out = encodeTransitionParams(def, {
    softness: 42,
    direction: "from-right",
    dipColor: "#ff0000",
    enabled: true,
  });
  assert.deepEqual(out, {
    softness: 42,
    direction: 1,
    dipColorR: 255,
    dipColorG: 0,
    dipColorB: 0,
    dipColorN: 1,
    enabled: 1,
  });
});

test("garbage values can never become NaN uniforms", () => {
  const out = encodeTransitionParams(def, {
    softness: "not-a-number" as unknown as number,
    direction: "???" as unknown as string,
    dipColor: "###" as unknown as string,
    enabled: "yes" as unknown as boolean,
  });
  for (const [k, v] of Object.entries(out)) {
    assert.ok(Number.isFinite(v), `${k} = ${v}`);
  }
});

test("legacy numeric uniforms pass through; non-numeric ones are dropped", () => {
  assert.deepEqual(encodeTransitionParams(def, { u_exposure: 30 }), { u_exposure: 30 });
  assert.deepEqual(
    encodeTransitionParams(def, { u_weird: "#fff" as unknown as number }),
    {}
  );
});

test("structural keys are not uniforms", () => {
  assert.deepEqual(encodeTransitionParams(def, { duration: 0.5, easing: "ease-in" }), {});
});

test("normalizeLegacyParams keeps only finite numbers", () => {
  assert.deepEqual(normalizeLegacyParams({ a: 1, b: Number.NaN }), { a: 1 });
  assert.deepEqual(normalizeLegacyParams(undefined), {});
});

test("resolveUniformBag layers user values over shader defaults", () => {
  const out = resolveUniformBag(def, { softness: 10 }, { softness: 99, extra: 1 });
  assert.deepEqual(out, { softness: 10, extra: 1 });
});
