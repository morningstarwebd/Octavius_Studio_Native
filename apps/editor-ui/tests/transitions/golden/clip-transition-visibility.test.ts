/**
 * Unit tests for getClipTransitionVisibility helper.
 *
 * Tests the BETWEEN vs IN/OUT distinction:
 * - Incoming clip B: hidden ONLY after compositorReady (prevents black
 *   screen during real-time playback — B stays visible as fallback
 *   behind the transparent canvas until compositor has a valid frame)
 * - Outgoing clip A: hidden only after compositorReady
 * - Edge (IN/OUT) transitions: outgoing hidden only after compositorReady
 * - Non-transition clips: never affected
 *
 * Run with: node --import tsx --test tests/transitions/golden/clip-transition-visibility.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { getClipTransitionVisibility } from "../../../src/features/editor/player/clip-transition-visibility";
import type { Transition, TransitionSource } from "../../../src/features/editor/engine/engine-core";

// ── Fixtures ─────────────────────────────────────────────────────

function makeBetweenTransition(
  outgoingId: string,
  incomingId: string,
): { transition: Transition; incomingSource: TransitionSource } {
  return {
    transition: {
      id: `t-${outgoingId}-${incomingId}`,
      outgoingClipId: outgoingId,
      incomingClipId: incomingId,
      kind: "cross-dissolve",
      durationMs: 1000,
      placement: "BETWEEN",
    } as Transition,
    incomingSource: { type: "clip", clip: { id: incomingId } as any },
  };
}

function makeEdgeTransition(
  outgoingId: string,
  placement: "IN" | "OUT",
): { transition: Transition; incomingSource: TransitionSource } {
  return {
    transition: {
      id: `t-edge-${outgoingId}`,
      outgoingClipId: outgoingId,
      incomingClipId: null,
      kind: "cross-dissolve",
      durationMs: 1000,
      placement,
    } as Transition,
    incomingSource: { type: "black" },
  };
}

// ── Tests ────────────────────────────────────────────────────────

describe("getClipTransitionVisibility", () => {
  describe("no overlap", () => {
    test("returns null when not in WebGL overlap", () => {
      const result = getClipTransitionVisibility(
        { id: "clip-a" },
        [makeBetweenTransition("clip-a", "clip-b")],
        false, // inWebGLOverlap
        false, // compositorReady
      );
      assert.equal(result, null);
    });
  });

  describe("BETWEEN transitions", () => {
    test("incoming clip B is hidden ONLY after compositorReady", () => {
      const transition = makeBetweenTransition("clip-a", "clip-b");

      // Before compositor ready — B stays VISIBLE as a fallback behind the
      // transparent canvas (prevents black screen during real-time playback).
      const beforeReady = getClipTransitionVisibility(
        { id: "clip-b" },
        [transition],
        true,  // inWebGLOverlap
        false, // compositorReady
      );
      assert.equal(beforeReady, null);

      // After compositor ready — canvas has a valid frame, B can be hidden.
      const afterReady = getClipTransitionVisibility(
        { id: "clip-b" },
        [transition],
        true,  // inWebGLOverlap
        true,  // compositorReady
      );
      assert.deepEqual(afterReady, { opacity: 0 });
    });

    test("critical playback sequence: no black frame during compositor bring-up", () => {
      const transition = makeBetweenTransition("clip-a", "clip-b");
      const seq: Array<{
        step: string;
        compositorReady: boolean;
        expectA: { opacity: 0 } | null;
        expectB: { opacity: 0 } | null;
      }> = [
        // 1. Transition becomes active, compositor not ready yet.
        //    A + B BOTH remain visible — they can never both be hidden
        //    while the canvas is still empty (the black-screen condition).
        {
          step: "1. transition active; compositor not ready",
          compositorReady: false,
          expectA: null,
          expectB: null,
        },
        // 2. Compositor produces its first valid frame → compositorReady.
        {
          step: "2. first compositor frame ready",
          compositorReady: true,
          expectA: { opacity: 0 },
          expectB: { opacity: 0 },
        },
      ];

      for (const s of seq) {
        const a = getClipTransitionVisibility(
          { id: "clip-a" },
          [transition],
          true, // inWebGLOverlap
          s.compositorReady,
        );
        const b = getClipTransitionVisibility(
          { id: "clip-b" },
          [transition],
          true, // inWebGLOverlap
          s.compositorReady,
        );
        assert.deepEqual(a, s.expectA, `[${s.step}] outgoing A visibility`);
        assert.deepEqual(b, s.expectB, `[${s.step}] incoming B visibility`);

        // Invariant: never hide ALL fallback clips before the compositor
        // has a valid frame.  If A and B are both hidden while the canvas
        // is not ready, the viewer sees black.
        if (!s.compositorReady) {
          assert.ok(
            a === null || b === null,
            `[${s.step}] at least one DOM clip must stay visible`,
          );
        }
      }
    });

    test("outgoing clip A is hidden ONLY when compositorReady", () => {
      const transition = makeBetweenTransition("clip-a", "clip-b");

      // Before compositor ready — A stays visible
      const beforeReady = getClipTransitionVisibility(
        { id: "clip-a" },
        [transition],
        true,  // inWebGLOverlap
        false, // compositorReady
      );
      assert.equal(beforeReady, null);

      // After compositor ready — A is hidden
      const afterReady = getClipTransitionVisibility(
        { id: "clip-a" },
        [transition],
        true,  // inWebGLOverlap
        true,  // compositorReady
      );
      assert.deepEqual(afterReady, { opacity: 0 });
    });

    test("non-transition clip is never affected", () => {
      const transition = makeBetweenTransition("clip-a", "clip-b");

      const result = getClipTransitionVisibility(
        { id: "clip-c" },
        [transition],
        true,  // inWebGLOverlap
        true,  // compositorReady
      );
      assert.equal(result, null);
    });
  });

  describe("edge (IN/OUT) transitions", () => {
    test("outgoing clip A is hidden only when compositorReady", () => {
      const transition = makeEdgeTransition("clip-a", "OUT");

      // Before compositor ready
      const beforeReady = getClipTransitionVisibility(
        { id: "clip-a" },
        [transition],
        true,  // inWebGLOverlap
        false, // compositorReady
      );
      assert.equal(beforeReady, null);

      // After compositor ready
      const afterReady = getClipTransitionVisibility(
        { id: "clip-a" },
        [transition],
        true,  // inWebGLOverlap
        true,  // compositorReady
      );
      assert.deepEqual(afterReady, { opacity: 0 });
    });

    test("no incoming clip to accidentally hide (incomingSource is black)", () => {
      const transition = makeEdgeTransition("clip-a", "OUT");

      // The incoming side is black — no clip id to match
      const result = getClipTransitionVisibility(
        { id: "clip-a" },
        [transition],
        true,  // inWebGLOverlap
        false, // compositorReady
      );
      // clip-a matches outgoing → null (compositor not ready)
      assert.equal(result, null);
    });
  });

  describe("multiple transitions", () => {
    test("handles multiple active transitions (first match wins)", () => {
      const t1 = makeBetweenTransition("clip-a", "clip-b");
      const t2 = makeBetweenTransition("clip-c", "clip-d");

      // clip-b matches t1's incoming (compositor not ready → B stays visible)
      const resultB = getClipTransitionVisibility(
        { id: "clip-b" },
        [t1, t2],
        true,
        false,
      );
      assert.equal(resultB, null);

      // clip-d matches t2's incoming (compositor not ready → D stays visible)
      const resultD = getClipTransitionVisibility(
        { id: "clip-d" },
        [t1, t2],
        true,
        false,
      );
      assert.equal(resultD, null);

      // Incoming clips hidden once compositorReady (same first-match rule)
      const resultBReady = getClipTransitionVisibility(
        { id: "clip-b" },
        [t1, t2],
        true,
        true,
      );
      assert.deepEqual(resultBReady, { opacity: 0 });

      // clip-a matches t1's outgoing (before ready)
      const resultA = getClipTransitionVisibility(
        { id: "clip-a" },
        [t1, t2],
        true,
        false,
      );
      assert.equal(resultA, null);

      // clip-a matches t1's outgoing (after ready)
      const resultAReady = getClipTransitionVisibility(
        { id: "clip-a" },
        [t1, t2],
        true,
        true,
      );
      assert.deepEqual(resultAReady, { opacity: 0 });
    });
  });

  describe("edge cases", () => {
    test("empty transitions array returns null", () => {
      const result = getClipTransitionVisibility(
        { id: "clip-a" },
        [],
        true,
        true,
      );
      assert.equal(result, null);
    });

    test("clip id does not match any transition", () => {
      const transition = makeBetweenTransition("clip-a", "clip-b");
      const result = getClipTransitionVisibility(
        { id: "clip-z" },
        [transition],
        true,
        true,
      );
      assert.equal(result, null);
    });
  });
});
