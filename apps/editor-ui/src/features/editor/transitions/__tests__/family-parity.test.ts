import { describe, it, before } from "node:test";
import assert from "node:assert/strict";
import {
  FAMILY_OF_KIND,
  FAMILY_RENDERER,
  UnsupportedTransitionError,
  assertFamilyMapConsistency,
  getFamily,
  kindsOfFamily,
  type TransitionFamily,
} from "../family-map";
import { hasTransitionShader, TRANSITION_SHADERS } from "../../render/transition-shaders";
import {
  renderTransitionFrame,
  resolveFamily,
  resolveParameters,
  resolveTransition,
} from "../pipeline";
import { TransitionEngine } from "../../render/transition-engine";

const FAMILIES: TransitionFamily[] = [
  "blend",
  "wipe",
  "transform",
  "distortion",
  "perspective",
  "overlay",
];

function makeCanvas(
  w: number,
  h: number,
  fill: [number, number, number, number],
): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const ctx = c.getContext("2d")!;
  ctx.fillStyle = `rgba(${fill[0]},${fill[1]},${fill[2]},${fill[3] / 255})`;
  ctx.fillRect(0, 0, w, h);
  return c;
}

function tryCreateEngine(): TransitionEngine | null {
  if (typeof document === "undefined") return null;
  const c = document.createElement("canvas");
  const gl = c.getContext("webgl2");
  if (!gl) return null;
  const engine = new TransitionEngine();
  try {
    engine.initialize(c as HTMLCanvasElement);
  } catch {
    return null;
  }
  return engine;
}

describe("transition family map integrity", () => {
  it("every registered shader kind is classified into exactly one family", () => {
    for (const kind of Object.keys(TRANSITION_SHADERS)) {
      assert.ok(FAMILY_OF_KIND[kind], `kind ${kind} has no family`);
      assert.ok(getFamily(kind));
      assert.equal(hasTransitionShader(kind), true);
    }
  });

  it("every family entry has a registered shader (no dangling families)", () => {
    for (const kind of Object.keys(FAMILY_OF_KIND)) {
      assert.equal(hasTransitionShader(kind), true, `kind ${kind}`);
    }
  });

  it("consistency assertion passes", () => {
    assert.doesNotThrow(() => assertFamilyMapConsistency());
  });

  it("each family resolves to a named renderer with inputs/outputs", () => {
    for (const family of FAMILIES) {
      const desc = FAMILY_RENDERER[family];
      assert.match(desc.renderer, /Renderer$/);
      assert.ok(desc.inputs.length > 0);
      assert.ok(desc.outputs.length > 0);
    }
  });
});

describe("pipeline resolve stages", () => {
  it("resolveTransition throws for unknown kind", () => {
    assert.throws(() => resolveTransition("does-not-exist"), UnsupportedTransitionError);
  });

  it("resolveFamily returns the family from the map", () => {
    assert.equal(resolveFamily("slide"), "transform");
    assert.equal(resolveFamily("clockWipe"), "wipe");
    assert.equal(resolveFamily("fade"), "blend");
  });

  it("resolveFamily throws for unsupported kind", () => {
    assert.throws(() => resolveFamily("nope"), UnsupportedTransitionError);
  });

  it("resolveParameters merges shader defaults and applies overrides", () => {
    const params = resolveParameters("slide");
    assert.equal(typeof params, "object");
    const override = resolveParameters("slide", { pct: 0.5 });
    assert.equal(override.pct, 0.5);
  });
});

describe("family-level parity (0/25/50/75/100%)", () => {
  const engine = tryCreateEngine();
  const progressSteps = [0, 0.25, 0.5, 0.75, 1];
  let warned = false;

  before(() => {
    if (!engine && !warned) {
      console.warn(
        "WebGL2 unavailable in test env; skipping live frame render checks.",
      );
      warned = true;
    }
  });

  for (const family of FAMILIES) {
    const kinds = kindsOfFamily(family);
    it(`${family}: ${kinds.length} kinds all render through one path`, () => {
      assert.ok(kinds.length > 0);
      for (const kind of kinds) {
        assert.equal(getFamily(kind), family);
        assert.equal(hasTransitionShader(kind), true);
      }
    });

    if (engine) {
      it(`${family}: renders frames at 0/25/50/75/100% without throwing`, () => {
        const size = { width: 64, height: 64, frameRate: 30 };
        const a = makeCanvas(64, 64, [255, 0, 0, 255]);
        const b = makeCanvas(64, 64, [0, 0, 255, 255]);
        for (const p of progressSteps) {
          const { canvas, renderer } = renderTransitionFrame(engine, {
            kind: kinds[0],
            progress: p,
            durationMs: 1000,
            outgoing: a,
            incoming: b,
            size,
            frame: Math.round(p * 4),
          });
          assert.equal(renderer, FAMILY_RENDERER[family].renderer);
          assert.equal(canvas.width, 64);
          assert.equal(canvas.height, 64);
        }
      });
    }
  }
});
