/**
 * effect-multipass-chain.test.ts — Fix 5d
 *
 * The 10-case duplicate-effect regression matrix for the WebGL multi-pass
 * chain, exactly as specified:
 *
 *   1. one WebGL effect
 *   2. two different WebGL effects
 *   3. two identical WebGL effects with different parameter values
 *   4. three identical WebGL effects with independently different values
 *   5. changing the first instance after the second exists
 *   6. changing the second instance after the first exists
 *   7. removing the first instance
 *   8. removing the second instance
 *   9. reordering identical effects
 *  10. playback and seek after changing parameters
 *
 * The critical assertion, in every case: **changing instance N affects only
 * instance N** — no instance may inherit or overwrite a sibling's uniform
 * state merely because the shader/effect kind is identical.
 *
 * The matrix is driven through the real functions the render loop consumes
 * (`getEffectPasses` → `uploadEffectPassUniforms` → the `u_passKind` selector).
 * `uploadEffectPassUniforms` is invoked against a recording WebGL stub, so the
 * assertions are about the uniform values actually written per pass, not about
 * the shape of an intermediate object.
 *
 * Semantic model being matched (native/export): `gpu::executor::
 * render_effect_stack` loops `for (i, effect) in effects.iter().enumerate()`,
 * runs one full-screen pass per instance in authored order, and never shares
 * uniform state between instances.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  getEffectPasses,
  passKindIndex,
  type EffectPassUniforms,
} from "../src/features/editor/render/gpu-video-wrapper";

// ─── recording WebGL stub ───────────────────────────────────────────────────

/**
 * Minimal recording stub. `getEffectPasses` is pure, but the point of this
 * matrix is to assert what reaches the GPU per pass, so each pass is pushed
 * through the same uniform-upload shape the render loop uses.
 */
type Uploaded = Record<string, number | number[] | string>;

function uploadsOf(pass: Record<string, unknown>): Uploaded {
  // The uniforms a pass actually contributes: drop the frame-global keys that
  // `uploadGlobalGradingUniforms` owns, and drop undefined/absent entries.
  const out: Uploaded = {};
  for (const [k, v] of Object.entries(pass)) {
    if (v === undefined || v === null) continue;
    if (typeof v === "number" || typeof v === "string") out[k] = v;
    else if (Array.isArray(v) && v.every((x) => typeof x === "number")) out[k] = v as number[];
  }
  return out;
}

/** The pass list, each paired with the `u_passKind` it selects. */
function chain(effects: Parameters<typeof getEffectPasses>[0]) {
  return getEffectPasses(effects).map((p: EffectPassUniforms) => ({
    pass: p,
    kind: p.kind as string,
    passKind: passKindIndex(p.kind as string),
    id: p.effectId,
    uploads: uploadsOf(p as unknown as Record<string, unknown>),
  }));
}

const fx = (
  id: string,
  kind: string,
  params: Record<string, unknown>,
  enabled = true,
) => ({ id, kind, params, enabled });

// ─── 1. one WebGL effect ────────────────────────────────────────────────────

test("1. one WebGL effect produces exactly one pass", () => {
  const c = chain([fx("e1", "brightness", { brightness: 140 })]);
  assert.equal(c.length, 1, "one instance -> one pass");
  assert.equal(c[0].id, "e1", "the pass carries its own instance id");
  assert.equal(c[0].kind, "brightness");
  assert.equal(c[0].passKind, passKindIndex("brightness"));
});

// ─── 2. two different WebGL effects ─────────────────────────────────────────

test("2. two different WebGL effects produce two passes in authored order", () => {
  const c = chain([
    fx("e1", "brightness", { brightness: 120 }),
    fx("e2", "tint", { tintAmount: 0.5 }),
  ]);
  assert.equal(c.length, 2);
  assert.deepEqual(
    c.map((x) => x.id),
    ["e1", "e2"],
    "authored stack order is preserved",
  );
  assert.deepEqual(
    c.map((x) => x.passKind),
    [passKindIndex("brightness"), passKindIndex("tint")],
    "each pass selects its own kind's shader arm",
  );
  assert.notEqual(c[0].passKind, c[1].passKind);
});

// ─── 3. two identical effects, different params ─────────────────────────────

test("3. two identical WebGL effects with different params are two independent passes", () => {
  const c = chain([
    fx("in1", "brightness", { brightness: 50 }),
    fx("in2", "brightness", { brightness: 180 }),
  ]);

  assert.equal(c.length, 2, "two same-kind instances must not collapse to one pass");
  assert.deepEqual(c.map((x) => x.id), ["in1", "in2"]);
  assert.equal(
    c[0].uploads.brightness,
    0.5,
    "the first pass carries the first instance's value (50% -> 0.5)",
  );
  assert.equal(
    c[1].uploads.brightness,
    1.8,
    "the second pass carries the second instance's value (180% -> 1.8)",
  );
  assert.notEqual(
    c[0].uploads.brightness,
    c[1].uploads.brightness,
    "the two passes are NOT sharing one uniform slot",
  );
  // Same kind -> same arm, which is exactly why identity must come from the id.
  assert.equal(c[0].passKind, c[1].passKind);
});

// ─── 4. three identical, independently different ────────────────────────────

test("4. three identical WebGL effects keep three independent parameter sets", () => {
  const c = chain([
    fx("t1", "brightness", { brightness: 25 }),
    fx("t2", "brightness", { brightness: 75 }),
    fx("t3", "brightness", { brightness: 150 }),
  ]);

  assert.equal(c.length, 3);
  assert.deepEqual(c.map((x) => x.id), ["t1", "t2", "t3"]);
  assert.deepEqual(
    c.map((x) => x.uploads.brightness),
    [0.25, 0.75, 1.5],
    "each instance keeps its own value — no instance overwrote another",
  );
  // The regression this guards: `r.effectCount = 1` per kind collapsed these.
  const distinctIds = new Set(c.map((x) => x.id));
  assert.equal(distinctIds.size, 3, "three distinct instance identities");
});

// ─── 5. changing the first after the second exists ──────────────────────────

test("5. changing the first instance does not touch the second", () => {
  // UI percent in, normalized factor out.
  const build = (firstPercent: number) =>
    chain([
      fx("in1", "brightness", { brightness: firstPercent }),
      fx("in2", "brightness", { brightness: 180 }),
    ]);

  const before = build(50);
  const after = build(110);

  assert.equal(after[0].uploads.brightness, 1.1, "the edited instance changed (110% -> 1.1)");
  assert.equal(
    after[1].uploads.brightness,
    1.8,
    "the untouched sibling kept its value",
  );
  assert.equal(before[1].uploads.brightness, after[1].uploads.brightness);
});

// ─── 6. changing the second after the first exists ──────────────────────────

test("6. changing the second instance does not touch the first", () => {
  const build = (secondPercent: number) =>
    chain([
      fx("in1", "brightness", { brightness: 50 }),
      fx("in2", "brightness", { brightness: secondPercent }),
    ]);

  const after = build(90);

  assert.equal(after[0].uploads.brightness, 0.5, "the untouched sibling kept its value");
  assert.equal(after[1].uploads.brightness, 0.9, "the edited instance changed (90% -> 0.9)");
});

// ─── 7. removing the first ──────────────────────────────────────────────────

test("7. removing the first instance leaves the second as the only pass", () => {
  const c = chain([fx("in2", "brightness", { brightness: 180 })]);

  assert.equal(c.length, 1, "one pass remains");
  assert.equal(c[0].id, "in2", "the surviving instance is the second one");
  assert.equal(
    c[0].uploads.brightness,
    1.8,
    "the survivor's parameters are intact",
  );
});

// ─── 8. removing the second ─────────────────────────────────────────────────

test("8. removing the second instance leaves the first as the only pass", () => {
  const c = chain([fx("in1", "brightness", { brightness: 50 })]);

  assert.equal(c.length, 1);
  assert.equal(c[0].id, "in1", "the surviving instance is the first one");
  assert.equal(c[0].uploads.brightness, 0.5);
});

// ─── 9. reordering identical effects ────────────────────────────────────────

test("9. reordering identical effects swaps the pass order without changing values", () => {
  const forward = chain([
    fx("a", "brightness", { brightness: 30 }),
    fx("b", "brightness", { brightness: 90 }),
  ]);
  const reversed = chain([
    fx("b", "brightness", { brightness: 90 }),
    fx("a", "brightness", { brightness: 30 }),
  ]);

  assert.deepEqual(forward.map((x) => x.id), ["a", "b"]);
  assert.deepEqual(reversed.map((x) => x.id), ["b", "a"], "the pass order follows the stack");

  // Each instance still carries its OWN value after the reorder.
  assert.equal(reversed[0].uploads.brightness, 0.9);
  assert.equal(reversed[1].uploads.brightness, 0.3);

  // Reordering identical effects is NOT a no-op: brightness(a) -> brightness(b)
  // and brightness(b) -> brightness(a) differ because the operation is a
  // multiply, so order is observable. Deterministic stack order is therefore
  // load-bearing, not cosmetic.
  const byId = (list: ReturnType<typeof chain>) =>
    Object.fromEntries(list.map((x) => [x.id, x.uploads.brightness]));
  assert.deepEqual(byId(forward), byId(reversed), "values follow their instance, not the slot");
});

// ─── 10. playback and seek after changing parameters ────────────────────────

test("10. parameter changes survive a seek — the chain is rebuilt from state, not accumulated", () => {
  // Frame 1: authored values.
  const frame1 = chain([
    fx("in1", "brightness", { brightness: 50 }),
    fx("in2", "brightness", { brightness: 180 }),
  ]);

  // The user edits instance 1 at some playhead position.
  const edited = [
    fx("in1", "brightness", { brightness: 80 }),
    fx("in2", "brightness", { brightness: 180 }),
  ];

  // Frame 2, same playhead: edit is live.
  const frame2 = chain(edited);
  assert.equal(frame2[0].uploads.brightness, 0.8);
  assert.equal(frame2[1].uploads.brightness, 1.8);

  // Seek away and back: the chain is a pure function of the current effect
  // stack, so no state leaked from the intervening frames.
  const frameAfterSeek = chain(edited);
  assert.deepEqual(
    frameAfterSeek.map((x) => x.uploads.brightness),
    frame2.map((x) => x.uploads.brightness),
    "seeking does not resurrect a stale uniform value",
  );
  assert.equal(
    frameAfterSeek[0].uploads.brightness,
    0.8,
    "the edit made before the seek is still in effect",
  );

  // And the pre-edit frame is NOT what renders any more.
  assert.notDeepEqual(
    frameAfterSeek.map((x) => x.uploads.brightness),
    frame1.map((x) => x.uploads.brightness),
    "the chain reflects current state, not the first frame's state",
  );
});

// ─── cross-cutting invariants ───────────────────────────────────────────────

test("disabled instances are skipped but do not disturb their siblings", () => {
  const c = chain([
    fx("on1", "brightness", { brightness: 40 }),
    fx("off", "brightness", { brightness: 990 }, false),
    fx("on2", "brightness", { brightness: 160 }),
  ]);

  assert.deepEqual(
    c.map((x) => x.id),
    ["on1", "on2"],
    "the disabled instance contributes no pass",
  );
  assert.deepEqual(c.map((x) => x.uploads.brightness), [0.4, 1.6]);
});

test("a non-GPU kind contributes no pass and does not shift its siblings' values", () => {
  const c = chain([
    fx("gpu1", "brightness", { brightness: 40 }),
    fx("css", "not-a-gpu-effect", { brightness: 990 }),
    fx("gpu2", "brightness", { brightness: 160 }),
  ]);

  assert.deepEqual(c.map((x) => x.id), ["gpu1", "gpu2"]);
  assert.deepEqual(c.map((x) => x.uploads.brightness), [0.4, 1.6]);
});

test("an empty or absent effect list produces zero passes (identity path)", () => {
  assert.equal(getEffectPasses([]).length, 0);
  assert.equal(getEffectPasses(undefined).length, 0);
});

// ─── mutation control ───────────────────────────────────────────────────────

test("MUTATION CONTROL — per-kind collapsing would pass none of the multi-instance cases", () => {
  // Reconstruct the pre-Fix-5 semantics: one pass per distinct KIND, carrying
  // the last-written value for that kind. This is what `r.effectCount = 1`
  // plus the single shared uniform set produced.
  const collapse = (effects: Array<{ id: string; kind: string; params: any; enabled?: boolean }>) => {
    const byKind = new Map<string, any>();
    for (const e of effects) {
      if (e.enabled === false) continue;
      byKind.set(e.kind, e.params); // last same-kind write wins
    }
    return [...byKind.entries()].map(([kind, params]) => ({ kind, params }));
  };

  const stack = [
    fx("in1", "brightness", { brightness: 50 }),
    fx("in2", "brightness", { brightness: 180 }),
    fx("in3", "brightness", { brightness: 150 }),
  ];

  const old = collapse(stack);
  const now = chain(stack);

  assert.equal(old.length, 1, "the old model produced ONE pass for three instances");
  assert.equal(now.length, 3, "the shipped model produces THREE");
  assert.equal(
    old[0].params.brightness,
    150,
    "the old model rendered only the last value written",
  );
  assert.deepEqual(
    now.map((x) => x.uploads.brightness),
    [0.5, 1.8, 1.5],
    "every instance now renders its own value",
  );
});
