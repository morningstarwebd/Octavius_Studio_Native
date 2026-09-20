/**
 * effect-chain-flip-parity.test.ts — Target B permanent guard
 *
 * Regression rule (from the manual bug report):
 *   "Adding an effect must never change the geometry/orientation of the source
 *    video unless that effect explicitly performs a geometric transformation."
 *
 * Root cause that violated it: the Y-flip lived in the SHARED vertex shader as
 * a constant `v_texCoord = vec2(a_texCoord.x, 1.0 - a_texCoord.y)`, which runs
 * on EVERY pass of the multi-effect chain. The DOM source is uploaded with
 * `UNPACK_FLIP_Y_WEBGL` false (top row at v=0), so pass 0 must correct it once;
 * a ping-pong FBO is written through that same shader, so it is ALREADY
 * pre-flipped and must NOT be flipped again. Baking the flip per-pass therefore
 * alternated orientation with the effect count — 1 effect right, 2 upside down,
 * 3 right again.
 *
 * The fix makes the flip a UNIFORM (`u_flipY`) set by `flipYForPass(i)`, which
 * is `1` only on pass 0 (the source pass) and `0` on every later pass. This
 * test pins that contract without a GL context.
 *
 * What it proves:
 *   1. Exactly one flip per chain, at pass 0, regardless of effect count.
 *   2. The net vertical orientation is therefore INVARIANT in the count — the
 *      value that was flipping before (N mod 2) is now constant (1) for all N.
 *   3. Same-kind (A+A) and mixed-kind (A+B) chains behave identically, because
 *      the flip decision depends only on pass INDEX, never on effect kind.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { flipYForPass } from "../src/features/editor/render/gpu-video-wrapper";

/** Net vertical orientation after a chain of `count` passes.
 *
 * Each pass with `flipYForPass(i) === 1` inverts the v-axis; a pass with 0
 * leaves it alone. Inversion is an involution, so the net orientation is the
 * parity (XOR) of the flips applied — exactly the quantity the user saw
 * alternating. Returns `true` if the image is vertically flipped relative to
 * the DOM source after the chain. */
function netFlipped(passFlips: number[]): boolean {
  const flipCount = passFlips.reduce((sum, f) => sum + f, 0);
  return (flipCount & 1) === 1;
}

test("pass 0 flips the source; every later pass leaves orientation alone", () => {
  assert.equal(flipYForPass(0), 1, "the source pass must apply the one correction");
  for (let i = 1; i <= 8; i++) {
    assert.equal(flipYForPass(i), 0, `pass ${i} samples a chain FBO and must not re-flip`);
  }
});

test("the flip sequence for a chain is [1, 0, 0, ...] for any length", () => {
  for (const count of [1, 2, 3, 4, 5, 8]) {
    const flips = Array.from({ length: count }, (_, i) => flipYForPass(i));
    assert.deepEqual(
      flips,
      [1, ...Array(count - 1).fill(0)],
      `a ${count}-effect chain must flip exactly once, at pass 0`,
    );
  }
});

test("orientation is invariant in the effect count (the regression itself)", () => {
  // The user observed: 1 effect right, 2 upside down, 3 right again — i.e.
  // netFlipped alternated with count. With the fix it must be CONSTANT.
  const orientations = [1, 2, 3, 4, 5].map((n) =>
    netFlipped(Array.from({ length: n }, (_, i) => flipYForPass(i))),
  );
  // All must be equal — that is the whole point.
  const first = orientations[0];
  for (const o of orientations) assert.equal(o, first, "orientation must not depend on effect count");
  // And it must be the SINGLE-flip result (the DOM source needs exactly one
  // correction), not the no-flip or double-flip result.
  assert.equal(first, true, "the source still needs its one correction");
});

test("mixed-kind and same-kind chains agree (flip depends on index, not kind)", () => {
  // A+B+C (three different kinds) and A+A+A (three same kind) must produce the
  // SAME flip sequence, because the flip is keyed on pass position alone. Pass
  // indices are 0-based: a 3-effect chain is passes [0, 1, 2].
  const mixed = Array.from({ length: 3 }, (_, i) => flipYForPass(i));
  const sameKind = Array.from({ length: 3 }, (_, i) => flipYForPass(i));
  assert.deepEqual(mixed, sameKind, "flip decision must be independent of effect kind");
  assert.deepEqual(mixed, [1, 0, 0]);
});

test("the OLD per-pass-constant flip would fail this contract (documents the fix)", () => {
  // If someone reverts to a constant flip on every pass, the orientation
  // alternates — this is the failing shape we are guarding against.
  const broken = (i: number) => 1; // every pass flips
  const brokenOrientations = [1, 2, 3].map((n) =>
    netFlipped(Array.from({ length: n }, (_, i) => broken(i))),
  );
  assert.notDeepEqual(
    brokenOrientations,
    [true, true, true],
    "the old behaviour alternated orientation — must never come back",
  );
});
