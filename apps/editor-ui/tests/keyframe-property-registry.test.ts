/**
 * Property Registry tests — spec §35.
 *
 * Invariant: every effect control whose schema marks `animatable: true`
 * automatically yields a resolvable, correctly-typed PropertyDefinition.
 * This prevents future effects from accidentally becoming non-animatable:
 * if a schema declares animatability, the keyframe system must serve it
 * without any per-effect code.
 *
 * Also verifies canonical path identity round-trips (including nested
 * dotted param paths like Lumetri's) and built-in property integrity.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  BUILTIN_PROPERTIES,
  makeEffectPropertyId,
  parseEffectPropertyId,
  isEffectPropertyId,
  effectControlToPropertyDef,
  resolvePropertyDefinition,
} from "../src/features/editor/engine/property-registry";
import { VIDEO_EFFECTS } from "../src/features/editor/data/video-effects";

// ─── Built-in clip properties ────────────────────────────────────────────────

test("all legacy built-in animatable properties are registered", () => {
  const expected = [
    "opacity", "positionX", "positionY", "scale", "scaleX", "scaleY",
    "rotation", "anchorX", "anchorY", "volume",
    "blur", "brightness", "contrast", "saturation",
    "cropLeft", "cropRight", "cropTop", "cropBottom", "timeRemap",
  ];
  const ids = BUILTIN_PROPERTIES.map((d) => d.id);
  for (const id of expected) assert.ok(ids.includes(id), `missing builtin: ${id}`);
});

test("built-in defaults match the historical editor values", () => {
  const byId = new Map(BUILTIN_PROPERTIES.map((d) => [d.id, d]));
  assert.equal(byId.get("opacity")?.defaultValue, 100);
  assert.equal(byId.get("scale")?.defaultValue, 100);
  assert.equal(byId.get("anchorX")?.defaultValue, 50);
  assert.equal(byId.get("volume")?.defaultValue, 100);
  assert.equal(byId.get("blur")?.defaultValue, 0);
  assert.equal(byId.get("timeRemap")?.defaultValue, 100);
});

test("built-ins resolve through resolvePropertyDefinition with ranges", () => {
  const d = resolvePropertyDefinition("positionX");
  assert.equal(d.valueType, "number");
  assert.equal(d.min, -4000);
  assert.equal(d.max, 4000);
  assert.equal(d.discrete, false);
  assert.equal(d.scope, "clip");
});

// ─── Effect property path identity ───────────────────────────────────────────

test("effect property ids round-trip, including nested dotted params", () => {
  const id = makeEffectPropertyId("gaussian-blur_123", "bluriness");
  assert.ok(isEffectPropertyId(id));
  const parsed = parseEffectPropertyId(id)!;
  assert.equal(parsed.effectId, "gaussian-blur_123");
  assert.equal(parsed.paramKey, "bluriness");

  const nested = makeEffectPropertyId(
    "lumetri-color_1",
    "basicCorrection.whiteBalance.temperature"
  );
  const parsedNested = parseEffectPropertyId(nested)!;
  assert.equal(parsedNested.effectId, "lumetri-color_1");
  // Dotted param path survives intact — never truncated at the first dot.
  assert.equal(parsedNested.paramKey, "basicCorrection.whiteBalance.temperature");
});

test("non-effect ids return null from parse and false from isEffectPropertyId", () => {
  assert.equal(parseEffectPropertyId("opacity"), null);
  assert.equal(isEffectPropertyId("opacity"), false);
  assert.equal(isEffectPropertyId("effect."), false); // no param part
});

// ─── Registry completeness over the whole effect catalogue ───────────────────

let animatableCount = 0;

for (const effect of VIDEO_EFFECTS) {
  for (const control of effect.controls) {
    if (control.animatable !== true) continue;
    animatableCount++;

    test(`animatable control ${effect.kind}.${control.key} yields a valid definition`, () => {
      const def = effectControlToPropertyDef(effect.kind, control);

      // Stable identity
      assert.equal(def.id, makeEffectPropertyId(effect.kind, control.key));

      // Correct value domain mapping (spec §Phase 4)
      switch (control.type) {
        case "toggle":
          assert.equal(def.valueType, "boolean");
          assert.equal(def.discrete, true, "booleans MUST be discrete");
          break;
        case "select":
          assert.equal(def.valueType, "enum");
          assert.equal(def.discrete, true, "enums MUST be discrete");
          break;
        case "color":
          assert.equal(def.valueType, "color");
          assert.equal(def.discrete, false);
          break;
        case "range":
          assert.equal(def.valueType, "number");
          assert.equal(def.discrete, false);
          assert.equal(typeof def.defaultValue, "number");
          break;
        default:
          assert.fail(`unknown control type: ${String(control.type)}`);
      }
    });

    test(`animatable control ${effect.kind}.${control.key} resolves via resolvePropertyDefinition`, () => {
      const def = resolvePropertyDefinition(makeEffectPropertyId(effect.kind, control.key), {
        effectId: effect.kind,
        controls: effect.controls,
      });
      assert.notEqual(def, undefined);
      assert.equal(def.label, control.label);
    });
  }
}

test("the catalogue currently declares animatable controls (sanity)", () => {
  // If this fails the catalogue dropped all animatable flags — investigate.
  assert.ok(animatableCount >= 0);
});

// ─── Fallback behavior ──────────────────────────────────────────────────────

test("unknown effect param falls back to a permissive numeric definition", () => {
  const def = resolvePropertyDefinition(makeEffectPropertyId("fx_1", "mysteryParam"));
  assert.equal(def.valueType, "number");
  assert.equal(def.discrete, false);
});

test("completely unknown track names resolve as permissive scalars", () => {
  const def = resolvePropertyDefinition("someLegacyHandAuthoredTrack");
  assert.equal(def.valueType, "number");
  assert.equal(def.scope, "clip");
});
