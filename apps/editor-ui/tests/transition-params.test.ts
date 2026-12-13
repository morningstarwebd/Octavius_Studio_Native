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
  const dip = getTransitionDef("ocx-dip-to-white");
  assert.ok(dip, "dip-to-white must be registered");
  assert.equal(defaultTransitionParams(dip!).dipColor, "#ffffff");
  const film = getTransitionDef("ocx-film-dissolve");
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
  // The canonical contracts:
  //   * softness is converted to the BAND at this boundary —
  //     `s_band = clamp(s_ui, 0, 100) / 100 × 0.15` — so 42 % is 0.063;
  //   * a colour control emits 0..1 channels, matching the GLSL
  //     (`u_dipColor_r`) and the WGSL dip colour.
  //
  // The retired values were `softness: 42` (raw percent) and
  // `dipColorR: 255` (raw byte), which the backends then had to
  // reinterpret — the native wipe consumed the percent as a band and was
  // 666× too wide.
  assert.deepEqual(out, {
    softness: 42 / 100 * 0.15,
    direction: 1,
    dipColorR: 1,
    dipColorG: 0,
    dipColorB: 0,
    enabled: 1,
  });
});

test("the softness band follows the canonical table", () => {
  // The contract: s_band = clamp(s_ui, 0, 100) / 100 × 0.15.
  const table: Array<[number, number]> = [
    [0, 0],
    [1, 0.0015],
    [50, 0.075],
    [100, 0.15],
  ];
  for (const [ui, band] of table) {
    assert.equal(
      encodeTransitionParams(def, { softness: ui }).softness,
      band,
      `softness ${ui} % must encode to the band ${band}`,
    );
  }
  // Out-of-range values clamp rather than overflow.
  assert.equal(encodeTransitionParams(def, { softness: -10 }).softness, 0);
  assert.equal(encodeTransitionParams(def, { softness: 250 }).softness, 0.15);
  assert.equal(encodeTransitionParams(def, { softness: Number.NaN }).softness, undefined);
});

test("the colour convention is 0..1 channels", () => {
  const out = encodeTransitionParams(def, { dipColor: "#ffffff" });
  assert.equal(out.dipColorR, 1);
  assert.equal(out.dipColorG, 1);
  assert.equal(out.dipColorB, 1);
  const half = encodeTransitionParams(def, { dipColor: "#808080" });
  assert.ok(
    Math.abs((half.dipColorR ?? 0) - 128 / 255) < 1e-9,
    "a mid grey must encode to its 0..1 value",
  );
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
  assert.deepEqual(
    encodeTransitionParams(def, { duration: 0.5, easing: "ease-in", placement: "IN" }),
    {},
    "duration, easing and placement describe the transition itself, not the shader",
  );
});

test("normalizeLegacyParams keeps only finite numbers", () => {
  assert.deepEqual(normalizeLegacyParams({ a: 1, b: Number.NaN }), { a: 1 });
  assert.deepEqual(normalizeLegacyParams(undefined), {});
});

test("resolveUniformBag layers user values over shader defaults", () => {
  const out = resolveUniformBag(def, { softness: 10 }, { softness: 99, extra: 1 });
  // The user's value wins, and it wins in the CANONICAL UNIT (the band), not
  // in the panel's percent: 10 % → 0.015.
  assert.deepEqual(out, { softness: 10 / 100 * 0.15, extra: 1 });
});
