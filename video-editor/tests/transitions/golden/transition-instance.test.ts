/**
 * Tests for the TransitionInstance model.
 *
 * Run with: node --import tsx --test tests/transitions/golden/transition-instance.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  createTransitionInstance,
  transitionInstanceId,
  isInstanceActive,
  involvedClipIds,
  sortByCutPoint,
  groupByOutgoing,
} from "../../../src/features/editor/engine/transition-instance";
import type { ClipRef, TransitionRef } from "../../../src/features/editor/engine/transition-context";

// ── Helpers ─────────────────────────────────────────────────────

function makeClipRef(
  id: string,
  displayFrom: number,
  displayTo: number,
  trimFromMs: number,
  trimToMs: number,
  type = "video",
  playbackRate = 1,
): ClipRef {
  return {
    id,
    display: { from: displayFrom, to: displayTo },
    trim: { from: trimFromMs, to: trimToMs },
    type,
    details: { playbackRate },
  };
}

function makeTransitionRef(
  id: string,
  outgoingId: string,
  incomingId: string | null,
  durationMs: number,
  alignment: "start" | "center" | "end" = "center",
  easing:
    | "linear"
    | "ease-in"
    | "ease-out"
    | "ease-in-out"
    | "ease-in-out-cubic" = "linear",
  params: Record<string, number> = {},
  reverse = false,
): TransitionRef {
  return {
    id,
    kind: "cross-dissolve",
    outgoingClipId: outgoingId,
    incomingClipId: incomingId,
    durationMs,
    alignment,
    easing,
    params,
    reverse,
  };
}

// ── ID Generation Tests ─────────────────────────────────────────

describe("transitionInstanceId", () => {
  test("deterministic: same inputs → same ID", () => {
    const id1 = transitionInstanceId("T1", "A", "B");
    const id2 = transitionInstanceId("T1", "A", "B");
    assert.equal(id1, id2);
  });

  test("different transition → different ID", () => {
    const id1 = transitionInstanceId("T1", "A", "B");
    const id2 = transitionInstanceId("T2", "A", "B");
    assert.notEqual(id1, id2);
  });

  test("different outgoing → different ID", () => {
    const id1 = transitionInstanceId("T1", "A", "B");
    const id2 = transitionInstanceId("T1", "C", "B");
    assert.notEqual(id1, id2);
  });

  test("different incoming → different ID", () => {
    const id1 = transitionInstanceId("T1", "A", "B");
    const id2 = transitionInstanceId("T1", "A", "C");
    assert.notEqual(id1, id2);
  });

  test("null incoming → 'none' suffix", () => {
    const id = transitionInstanceId("T1", "A", null);
    assert.equal(id, "T1__A__none");
  });

  test("format: transitionId__outgoingId__incomingId", () => {
    const id = transitionInstanceId("trans_001", "clip_a", "clip_b");
    assert.equal(id, "trans_001__clip_a__clip_b");
  });
});

// ── Factory Tests ───────────────────────────────────────────────

describe("createTransitionInstance", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
  const transition = makeTransitionRef("T1", "A", "B", 1000);

  test("creates a frozen instance", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    assert.ok(Object.isFrozen(inst), "instance is frozen");
  });

  test("populates all fields", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    assert.equal(inst.id, "T1__A__B");
    assert.equal(inst.transition, transition);
    assert.equal(inst.outgoing.id, "A");
    assert.equal(inst.incoming.id, "B");
    assert.equal(inst.cutPoint, 5000);
    assert.equal(inst.alignment, "center");
    assert.equal(inst.easing, "linear");
    assert.equal(inst.kind, "cross-dissolve");
    assert.equal(inst.reverse, false);
  });

  test("overlap geometry is computed", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    assert.ok(inst.overlapStart > 0, "overlapStart > 0");
    assert.ok(inst.overlapEnd > inst.overlapStart, "overlapEnd > overlapStart");
    assert.ok(inst.duration > 0, "duration > 0");
    assert.equal(inst.requestedDuration, 1000);
  });

  test("cutPoint equals outgoing.display.to", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    assert.equal(inst.cutPoint, outgoing.display.to);
  });
});

// ── at() Method Tests ───────────────────────────────────────────

describe("at() method", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
  const transition = makeTransitionRef("T1", "A", "B", 1000);

  test("returns a TransitionContext", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    const ctx = inst.at(5000, { width: 1920, height: 1080 }, 30);
    assert.equal(ctx.timeMs, 5000);
    assert.equal(ctx.renderSize.width, 1920);
    assert.equal(ctx.fps, 30);
    assert.ok(ctx.overlap, "overlap exists");
    assert.equal(typeof ctx.overlap.isActive, "function");
  });

  test("context at cut point is active", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    const ctx = inst.at(5000, { width: 1920, height: 1080 }, 30);
    assert.equal(ctx.isActive, true);
  });

  test("context far from cut is inactive", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    const ctx = inst.at(3000, { width: 1920, height: 1080 }, 30);
    assert.equal(ctx.isActive, false);
  });

  test("different render sizes produce same overlap", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    const ctx1 = inst.at(5000, { width: 1920, height: 1080 }, 30);
    const ctx2 = inst.at(5000, { width: 3840, height: 2160 }, 60);
    assert.equal(ctx1.overlap.presentationWindow.start, ctx2.overlap.presentationWindow.start);
    assert.equal(ctx1.overlap.presentationWindow.end, ctx2.overlap.presentationWindow.end);
  });
});

// ── Query Helper Tests ──────────────────────────────────────────

describe("isInstanceActive", () => {
  const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
  const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
  const transition = makeTransitionRef("T1", "A", "B", 1000);

  test("active within overlap", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    assert.equal(isInstanceActive(inst, 5000), true);
  });

  test("inactive outside overlap", () => {
    const inst = createTransitionInstance(transition, outgoing, incoming);
    assert.equal(isInstanceActive(inst, 3000), false);
  });
});

describe("involvedClipIds", () => {
  test("returns both clip IDs", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const transition = makeTransitionRef("T1", "A", "B", 1000);
    const inst = createTransitionInstance(transition, outgoing, incoming);
    assert.deepEqual(involvedClipIds(inst), ["A", "B"]);
  });
});

describe("sortByCutPoint", () => {
  test("sorts by cut point ascending", () => {
    const outA = makeClipRef("A", 0, 3000, 0, 5000);
    const inB = makeClipRef("B", 3000, 6000, 1000, 7000);
    const outB = makeClipRef("B", 3000, 6000, 1000, 7000);
    const inC = makeClipRef("C", 6000, 9000, 2000, 10000);

    const t1 = makeTransitionRef("T1", "A", "B", 500);
    const t2 = makeTransitionRef("T2", "B", "C", 500);

    const inst1 = createTransitionInstance(t1, outA, inB);
    const inst2 = createTransitionInstance(t2, outB, inC);

    const sorted = sortByCutPoint([inst2, inst1]);
    assert.equal(sorted[0].cutPoint, 3000, "first cut");
    assert.equal(sorted[1].cutPoint, 6000, "second cut");
  });

  test("does not mutate original array", () => {
    const outA = makeClipRef("A", 0, 3000, 0, 5000);
    const inB = makeClipRef("B", 3000, 6000, 1000, 7000);
    const outB = makeClipRef("B", 3000, 6000, 1000, 7000);
    const inC = makeClipRef("C", 6000, 9000, 2000, 10000);

    const t1 = makeTransitionRef("T1", "A", "B", 500);
    const t2 = makeTransitionRef("T2", "B", "C", 500);

    const inst1 = createTransitionInstance(t1, outA, inB);
    const inst2 = createTransitionInstance(t2, outB, inC);

    const original = [inst2, inst1];
    sortByCutPoint(original);
    assert.equal(original[0].id, "T2__B__C", "original unchanged");
  });
});

describe("groupByOutgoing", () => {
  test("groups instances by outgoing clip", () => {
    const outA = makeClipRef("A", 0, 3000, 0, 5000);
    const inB = makeClipRef("B", 3000, 6000, 1000, 7000);
    const outB = makeClipRef("B", 3000, 6000, 1000, 7000);
    const inC = makeClipRef("C", 6000, 9000, 2000, 10000);
    const outB2 = makeClipRef("B", 3000, 6000, 1000, 7000);
    const inD = makeClipRef("D", 6000, 9000, 2000, 10000);

    const t1 = makeTransitionRef("T1", "A", "B", 500);
    const t2 = makeTransitionRef("T2", "B", "C", 500);
    const t3 = makeTransitionRef("T3", "B", "D", 500);

    const inst1 = createTransitionInstance(t1, outA, inB);
    const inst2 = createTransitionInstance(t2, outB, inC);
    const inst3 = createTransitionInstance(t3, outB2, inD);

    const groups = groupByOutgoing([inst1, inst2, inst3]);
    assert.equal(groups.size, 2);
    assert.equal(groups.get("A")!.length, 1);
    assert.equal(groups.get("B")!.length, 2);
  });
});

// ── Handle Clipping Tests ───────────────────────────────────────

describe("handle clipping", () => {
  test("insufficient handles: duration is clipped", () => {
    // A: display [0, 3000], source [0, 3300] → outgoing handle = 300ms
    const outgoing = makeClipRef("A", 0, 3000, 0, 3300);
    const incoming = makeClipRef("B", 3000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const inst = createTransitionInstance(t, outgoing, incoming);

    assert.ok(inst.duration < 1000, `duration clipped: ${inst.duration}`);
    assert.equal(inst.requestedDuration, 1000, "requested preserved");
  });

  test("sufficient handles: full duration", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center");
    const inst = createTransitionInstance(t, outgoing, incoming);

    assert.equal(inst.duration, 1000, "full duration");
  });
});

// ── Edge Cases ──────────────────────────────────────────────────

describe("edge cases", () => {
  test("zero duration transition", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 0);
    const inst = createTransitionInstance(t, outgoing, incoming);

    assert.equal(inst.duration, 0);
    assert.equal(inst.overlapStart, inst.overlapEnd);
  });

  test("different alignments produce different overlap geometry", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);

    const tCenter = makeTransitionRef("T1", "A", "B", 1000, "center");
    const tStart = makeTransitionRef("T2", "A", "B", 1000, "start");
    const tEnd = makeTransitionRef("T3", "A", "B", 1000, "end");

    const instCenter = createTransitionInstance(tCenter, outgoing, incoming);
    const instStart = createTransitionInstance(tStart, outgoing, incoming);
    const instEnd = createTransitionInstance(tEnd, outgoing, incoming);

    // Center: [4500, 5500]
    assert.equal(instCenter.overlapStart, 4500);
    assert.equal(instCenter.overlapEnd, 5500);

    // Start: [5000, 6000]
    assert.equal(instStart.overlapStart, 5000);
    assert.equal(instStart.overlapEnd, 6000);

    // End: [4000, 5000]
    assert.equal(instEnd.overlapStart, 4000);
    assert.equal(instEnd.overlapEnd, 5000);
  });

  test("params and reverse are preserved", () => {
    const outgoing = makeClipRef("A", 0, 5000, 0, 8000);
    const incoming = makeClipRef("B", 5000, 10000, 2000, 12000);
    const t = makeTransitionRef("T1", "A", "B", 1000, "center", "linear", { intensity: 0.8 }, true);
    const inst = createTransitionInstance(t, outgoing, incoming);

    assert.deepEqual(inst.params, { intensity: 0.8 });
    assert.equal(inst.reverse, true);
  });
});
