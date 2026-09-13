/**
 * trim-logic.test.ts
 *
 * Unit tests for non-destructive edge trimming: source recovery bounds,
 * ripple (all-track downstream shift), linked-AV sync, and transition shrink.
 */

import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  clampTrim,
  softBoundsMs,
  hardBoundsMs,
  computeTrimEdge,
  MIN_CLIP_MS,
} from "../trim-logic";
import type { Clip } from "../engine-core";

function makeClip(over: Partial<Clip>): Clip {
  return {
    type: "video",
    trackId: "t1",
    name: "c",
    display: { from: 0, to: 10000 },
    trim: { from: 0, to: 10000 },
    transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
    details: {},
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
    sourceDuration: 60,
    ...over,
  } as unknown as Clip;
}

describe("bounds + clampTrim", () => {
  it("hard bound is the full master source", () => {
    const c = makeClip({ insertionIn: 10000, insertionOut: 40000 });
    assert.deepEqual(hardBoundsMs(c), [0, 60000]);
    assert.deepEqual(softBoundsMs(c), [10000, 40000]);
  });

  it("never produces a zero/negative or sub-min window", () => {
    const out = clampTrim({ from: 5000, to: 5000 }, 0, 60000);
    assert.ok(out.to - out.from >= MIN_CLIP_MS);
    assert.ok(out.from < out.to);
  });

  it("clamps to the supplied bound", () => {
    const out = clampTrim({ from: 0, to: 999999 }, 0, 40000);
    assert.equal(out.to, 40000);
  });
});

describe("soft vs full recovery (hybrid bounds)", () => {
  // Clip inserted with Source-panel selection 10s-40s of a 60s master.
  const clip = makeClip({
    id: "A",
    display: { from: 0, to: 30000 },
    trim: { from: 10000, to: 40000 },
    insertionIn: 10000,
    insertionOut: 40000,
  });

  it("soft recovery cannot extend past insertionOut", () => {
    const res = computeTrimEdge(
      { A: clip },
      {},
      { clipId: "A", edge: "right", newTrim: { from: 10000, to: 60000 }, ripple: false, recovery: "soft" },
    );
    assert.equal(res.clips.A.trim.to, 40000);
    // Visible window is the source window length (40s-10s = 30s) → display unchanged.
    assert.equal(res.clips.A.display.to, 30000);
  });

  it("full recovery can reach the master source end", () => {
    const res = computeTrimEdge(
      { A: clip },
      {},
      { clipId: "A", edge: "right", newTrim: { from: 10000, to: 60000 }, ripple: false, recovery: "full" },
    );
    assert.equal(res.clips.A.trim.to, 60000);
    assert.equal(res.clips.A.display.to, 50000); // 40s visible (10s..60s)
  });

  it("soft recovery cannot reveal earlier than insertionIn on the left edge", () => {
    const res = computeTrimEdge(
      { A: clip },
      {},
      { clipId: "A", edge: "left", newTrim: { from: 0, to: 40000 }, ripple: false, recovery: "soft" },
    );
    assert.equal(res.clips.A.trim.from, 10000);
  });
});

describe("ripple (all tracks)", () => {
  const clips: Record<string, Clip> = {
    A: makeClip({ id: "A", trackId: "V1", display: { from: 0, to: 10000 }, trim: { from: 0, to: 10000 } }),
    B: makeClip({ id: "B", trackId: "V2", display: { from: 10000, to: 20000 }, trim: { from: 0, to: 10000 } }),
    Cap: makeClip({ id: "Cap", type: "caption", trackId: "S1", display: { from: 10000, to: 15000 }, trim: { from: 0, to: 5000 } }),
  };

  it("extends A and shifts all downstream clips (incl. captions) right", () => {
    const res = computeTrimEdge(clips, {}, {
      clipId: "A", edge: "right", newTrim: { from: 0, to: 12000 }, ripple: true,
    });
    assert.equal(res.clips.A.display.to, 12000);
    assert.equal(res.clips.B.display.from, 12000);
    assert.equal(res.clips.B.display.to, 22000);
    assert.equal(res.clips.Cap.display.from, 12000);
    assert.equal(res.clips.Cap.display.to, 17000);
  });

  it("non-ripple leaves downstream clips untouched", () => {
    const res = computeTrimEdge(clips, {}, {
      clipId: "A", edge: "right", newTrim: { from: 0, to: 12000 }, ripple: false,
    });
    assert.equal(res.clips.A.display.to, 12000);
    // Untouched clips are absent from the result (engine leaves them as-is).
    assert.equal(res.clips.B, undefined);
    assert.equal(res.clips.Cap, undefined); // caption NOT moved (orphan allowed)
  });

  it("left-edge ripple moves the head, downstream stays anchored", () => {
    // A[0,10000] trimmed head-in by 2000 → head follows mouse (A moves to
    // [2000,10000]), tail stays, downstream is not shifted — ripple is a
    // right-edge behavior.
    const res = computeTrimEdge(clips, {}, {
      clipId: "A", edge: "left", newTrim: { from: 2000, to: 10000 }, ripple: true,
    });
    assert.equal(res.clips.A.display.from, 2000); // head follows mouse
    assert.equal(res.clips.A.display.to, 10000); // tail anchored
    assert.equal(res.clips.B, undefined); // downstream untouched
    assert.equal(res.clips.Cap, undefined);
  });
});

describe("linked AV", () => {
  const clips: Record<string, Clip> = {
    V: makeClip({ id: "V", trackId: "V1", display: { from: 0, to: 10000 }, trim: { from: 0, to: 10000 }, linkGroupId: "g1" }),
    A: makeClip({ id: "A", trackId: "A1", display: { from: 0, to: 10000 }, trim: { from: 0, to: 10000 }, linkGroupId: "g1" }),
  };

  it("trimming the video head shifts the linked audio by the same delta", () => {
    const res = computeTrimEdge(clips, {}, {
      clipId: "V", edge: "right", newTrim: { from: 0, to: 8000 }, ripple: false,
    });
    assert.equal(res.clips.V.trim.to, 8000);
    assert.equal(res.clips.A.trim.to, 8000); // synced
    assert.equal(res.clips.A.display.to, 8000);
  });
});

describe("transition shrink (never grow)", () => {
  // The engine treats the visible clip duration as a handle fallback, so a trim
  // shrinks an over-long transition to fit instead of breaking it.
  const clip = makeClip({
    id: "A",
    display: { from: 0, to: 500 },
    trim: { from: 0, to: 12000 },
  });
  const clipB = makeClip({ id: "B", display: { from: 500, to: 10500 }, trim: { from: 0, to: 10000 } });
  const transitions = {
    T1: {
      id: "T1", kind: "fade", outgoingClipId: "A", incomingClipId: "B",
      placement: "BETWEEN" as const, durationMs: 2000, alignment: "center" as const,
      easing: "linear" as const, params: {}, reverse: false,
      handles: { leftAvailableMs: 2000, rightAvailableMs: 0, warning: false },
    },
  };

  it("right-edge trim shrinks an over-long transition to fit (never grows)", () => {
    const res = computeTrimEdge(
      { A: clip, B: clipB },
      transitions,
      { clipId: "A", edge: "right", newTrim: { from: 0, to: 500 }, ripple: false },
    );
    assert.ok(res.transitions.T1.durationMs <= 2000);
    assert.equal(res.transitions.T1.durationMs, 1000); // clamped to 2*min fallback(500)
  });

  it("does not grow a transition when handles are sufficient", () => {
    const res = computeTrimEdge(
      { A: clip, B: clipB },
      { T1: { ...transitions.T1, durationMs: 500 } },
      { clipId: "A", edge: "left", newTrim: { from: 1000, to: 12000 }, ripple: false },
    );
    const updated = res.transitions.T1;
    if (updated) assert.ok(updated.durationMs <= 500);
  });
});

describe("sourceDuration lets a shortened clip lengthen back to full", () => {
  it("extends a trimmed clip to its full master source", () => {
    // Extracted audio trimmed to 2s..6s of a 10s source, then lengthened out.
    const clip = makeClip({
      id: "A",
      display: { from: 0, to: 4000 },
      trim: { from: 2000, to: 6000 },
      sourceDuration: 10,
    });
    const res = computeTrimEdge({ A: clip }, {}, {
      clipId: "A", edge: "right", newTrim: { from: 2000, to: 10000 }, ripple: false,
    });
    assert.equal(res.clips.A.trim.from, 2000); // head unchanged
    assert.equal(res.clips.A.trim.to, 10000); // reached full source
    assert.equal(res.clips.A.display.to, 8000); // duration grew 4s -> 8s
  });
});

describe("no negative / invalid display", () => {
  // Regression: revealing more head-source than fits before timeline 0 must
  // clamp display.from to >= 0 instead of producing a negative startFrom.
  it("left-edge reveal never yields a negative display.from", () => {
    const clip = makeClip({
      id: "A",
      display: { from: 0, to: 3000 }, // only 3s shown
      trim: { from: 0, to: 12000 },    // 12s of source selected
    });
    const res = computeTrimEdge(
      { A: clip },
      {},
      { clipId: "A", edge: "left", newTrim: { from: -5000, to: 12000 }, ripple: false, recovery: "full" },
    );
    assert.ok(res.clips.A.display.from >= 0, "display.from must be >= 0");
    assert.ok(res.clips.A.display.to > res.clips.A.display.from);
  });

  it("ripple shift never pushes a clip's display.from below 0", () => {
    const clips: Record<string, Clip> = {
      A: makeClip({ id: "A", display: { from: 500, to: 2000 }, trim: { from: 0, to: 1500 } }),
      B: makeClip({ id: "B", display: { from: 2000, to: 3500 }, trim: { from: 0, to: 1500 } }),
    };
    const res = computeTrimEdge(clips, {}, {
      clipId: "A", edge: "right", newTrim: { from: 0, to: 2500 }, ripple: true,
    });
    for (const c of Object.values(res.clips)) {
      assert.ok(c.display.from >= 0, "ripple must not go negative");
    }
  });
});
