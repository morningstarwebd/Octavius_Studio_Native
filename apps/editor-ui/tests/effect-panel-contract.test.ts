import { test } from "node:test";
import assert from "node:assert/strict";

import {
  VIDEO_EFFECTS,
  getEffectDef,
  isEffectDisabled,
  EFFECT_CATEGORY_ORDER,
  DISABLED_EFFECT_CATEGORIES,
  type EffectControl,
} from "../src/features/editor/data/video-effects";

/**
 * Effect Control Panel workflow contract.
 *
 * Every adopted effect must be usable through the existing panel:
 * resolvable by kind, with typed defaults that match each control's own
 * type, so the generic row renderer hands the engine the value type the
 * control authored (number / string option / hex / boolean).
 */

/** Mirror of the panel's apply path (`effects-tab.tsx:268`). */
function applyDefaults(
  kind: string,
): Record<string, number | string | boolean> {
  const def = getEffectDef(kind);
  assert.ok(def, `getEffectDef(${kind})`);
  const params: Record<string, number | string | boolean> = {};
  for (const ctrl of def!.controls) params[ctrl.key] = ctrl.default;
  return params;
}

function checkControlContract(kind: string, ctrl: EffectControl) {
  const label = `${kind}.${ctrl.key}`;
  switch (ctrl.type) {
    case "range": {
      assert.equal(
        typeof ctrl.default,
        "number",
        `${label}: range default must be a number`,
      );
      if (ctrl.min !== undefined)
        assert.ok(
          (ctrl.default as number) >= ctrl.min,
          `${label}: default below min`,
        );
      if (ctrl.max !== undefined)
        assert.ok(
          (ctrl.default as number) <= ctrl.max,
          `${label}: default above max`,
        );
      break;
    }
    case "select": {
      assert.ok(
        ctrl.options && ctrl.options.length > 0,
        `${label}: select needs options`,
      );
      assert.ok(
        ctrl.options!.some((o) => o.value === ctrl.default),
        `${label}: select default "${String(ctrl.default)}" must be a real option value`,
      );
      break;
    }
    case "color": {
      assert.match(
        String(ctrl.default),
        /^#[0-9a-fA-F]{3}([0-9a-fA-F]{3})?$/,
        `${label}: color default must be hex`,
      );
      break;
    }
    case "toggle": {
      assert.equal(
        typeof ctrl.default,
        "boolean",
        `${label}: toggle default must be boolean`,
      );
      break;
    }
    case "text": {
      assert.equal(
        typeof ctrl.default,
        "string",
        `${label}: text default must be a string`,
      );
      break;
    }
  }
}

test("every registry kind resolves through the Effect Control Panel", () => {
  const kinds = new Set<string>();
  const ids = new Set<string>();
  for (const def of VIDEO_EFFECTS) {
    assert.ok(getEffectDef(def.kind), `kind ${def.kind} must resolve`);
    assert.ok(kinds.add(def.kind), `duplicate kind ${def.kind}`);
    assert.ok(ids.add(def.id), `duplicate id ${def.id}`);
    for (const ctrl of def.controls) checkControlContract(def.kind, ctrl);
  }
});

test("apply seeds typed defaults for every kind", () => {
  for (const def of VIDEO_EFFECTS) {
    const params = applyDefaults(def.kind);
    for (const ctrl of def.controls) {
      const v = params[ctrl.key];
      assert.equal(
        typeof v,
        typeof ctrl.default,
        `${def.kind}.${ctrl.key}: applied default type ${typeof v} != control ${typeof ctrl.default}`,
      );
    }
    // A panel that renders nothing is a broken effect unless it is
    // genuinely param-less (declared with an empty control list).
    assert.ok(
      def.controls.length > 0 || PARAMLESS.has(def.kind),
      `${def.kind} has no controls and is not declared param-less`,
    );
  }
});

test("param-less kinds are exactly the declared set", () => {
  const actual = VIDEO_EFFECTS.filter((d) => d.controls.length === 0).map(
    (d) => d.kind,
  );
  assert.deepEqual(actual.sort(), [...PARAMLESS].sort());
});

test("every kind lives in a real panel category", () => {
  const cats = new Set<string>(EFFECT_CATEGORY_ORDER);
  for (const def of VIDEO_EFFECTS) {
    assert.ok(cats.has(def.category), `${def.kind}: unknown category ${def.category}`);
  }
});

test("disabled kinds are exactly the product-gated categories", () => {
  // TS derives the gate from DISABLED_EFFECT_CATEGORIES (the Rust registry
  // mirrors it per-def); every def in a gated category must be disabled and
  // every def outside it must be applicable.
  for (const def of VIDEO_EFFECTS) {
    const want = DISABLED_EFFECT_CATEGORIES.has(def.category);
    assert.equal(
      isEffectDisabled(def.kind),
      want,
      `${def.kind}: isEffectDisabled disagrees with its category (${def.category})`,
    );
  }
});

test("reset rebuilds exactly the control defaults (handleReset parity)", () => {
  // The panel's reset replaces the bag wholesale with control defaults
  // plus a cleared __preset claim.
  const kind = "echo-glow";
  const def = getEffectDef(kind);
  assert.ok(def);
  const reset: Record<string, number | string | boolean> = {};
  for (const ctrl of def!.controls) reset[ctrl.key] = ctrl.default;
  reset.__preset = "";
  assert.equal(reset.threshold, 60);
  assert.equal(reset.color, "#ffd999");
  assert.equal(reset.__preset, "");
});

// Kinds that legitimately expose no controls.
const PARAMLESS = new Set(["black-white", "horizontal-flip", "vertical-flip"]);
