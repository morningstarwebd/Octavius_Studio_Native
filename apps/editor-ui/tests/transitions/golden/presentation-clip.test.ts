/**
 * Tests for the PresentationClip cache.
 *
 * Run with: node --import tsx --test tests/transitions/golden/presentation-clip.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  createPresentationClipCache,
  presentationSourceTime,
} from "../../../src/features/editor/engine/presentation-clip";
import type { ClipRef } from "../../../src/features/editor/engine/transition-context";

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

function assertApprox(
  actual: number,
  expected: number,
  tolerance: number,
  label: string,
) {
  const diff = Math.abs(actual - expected);
  assert.ok(
    diff <= tolerance,
    `${label}: expected ${expected}, got ${actual} (diff ${diff} > ${tolerance})`,
  );
}

// ── Basic Cache Tests ───────────────────────────────────────────

describe("createPresentationClipCache", () => {
  test("starts empty", () => {
    const cache = createPresentationClipCache();
    assert.equal(cache.size, 0);
  });

  test("returns PresentationClip with all fields", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const pc = cache.get({ clip, revision: 1 }, 0);

    assert.equal(pc.id, "A");
    assert.equal(pc.display.from, 0);
    assert.equal(pc.display.to, 5000);
    assert.equal(pc.type, "video");
    assert.equal(pc.sourceRevision, 1);
    assert.equal(pc.overlapRevision, 0);
    assert.equal(pc.isAdjusted, false);
    assert.equal(pc.transitionId, null);
  });

  test("result is frozen", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const pc = cache.get({ clip, revision: 1 }, 0);

    assert.ok(Object.isFrozen(pc), "PresentationClip frozen");
    assert.ok(Object.isFrozen(pc.display), "display frozen");
    assert.ok(Object.isFrozen(pc.trim), "trim frozen");
  });

  test("cache size increases on unique entries", () => {
    const cache = createPresentationClipCache();
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);

    cache.get({ clip: clipA, revision: 1 }, 0);
    assert.equal(cache.size, 1);

    cache.get({ clip: clipB, revision: 1 }, 0);
    assert.equal(cache.size, 2);
  });
});

// ── Cache Hit Tests ─────────────────────────────────────────────

describe("cache hits", () => {
  test("same clip + revision returns cached result", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc1 = cache.get({ clip, revision: 1 }, 0);
    const pc2 = cache.get({ clip, revision: 1 }, 0);
    assert.equal(pc1, pc2, "same reference = cache hit");
    assert.equal(cache.size, 1);
  });

  test("different overlap revision: cache miss", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc1 = cache.get({ clip, revision: 1 }, 0);
    const pc2 = cache.get({ clip, revision: 1 }, 1);
    assert.notEqual(pc1, pc2, "different overlap revision = cache miss");
    assert.equal(cache.size, 2);
  });

  test("different source revision: cache miss", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc1 = cache.get({ clip, revision: 1 }, 0);
    const pc2 = cache.get({ clip, revision: 2 }, 0);
    assert.notEqual(pc1, pc2, "different source revision = cache miss");
    assert.equal(cache.size, 2);
  });
});

// ── Invalidation Tests ──────────────────────────────────────────

describe("invalidation", () => {
  test("invalidate removes entries for a clip", () => {
    const cache = createPresentationClipCache();
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);

    cache.get({ clip: clipA, revision: 1 }, 0);
    cache.get({ clip: clipA, revision: 1 }, 1);
    cache.get({ clip: clipB, revision: 1 }, 0);
    assert.equal(cache.size, 3);

    cache.invalidate("A");
    assert.equal(cache.size, 1, "only B remains");
  });

  test("clear removes all entries", () => {
    const cache = createPresentationClipCache();
    const clipA = makeClipRef("A", 0, 5000, 0, 8000);
    const clipB = makeClipRef("B", 5000, 10000, 2000, 12000);

    cache.get({ clip: clipA, revision: 1 }, 0);
    cache.get({ clip: clipB, revision: 1 }, 0);
    assert.equal(cache.size, 2);

    cache.clear();
    assert.equal(cache.size, 0);
  });

  test("invalidate + re-get: returns fresh result", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc1 = cache.get({ clip, revision: 1 }, 0);
    cache.invalidate("A");
    const pc2 = cache.get({ clip, revision: 1 }, 0);
    assert.notEqual(pc1, pc2, "new entry after invalidation");
  });
});

// ── Transition Adjustment Tests ─────────────────────────────────

describe("transition adjustments", () => {
  test("outgoing clip: display.to extended to overlapEnd", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 4500,
      overlapEnd: 5500,
      outgoingClipId: "A",
      incomingClipId: "B",
    });

    assert.equal(pc.display.from, 0, "from unchanged");
    assert.equal(pc.display.to, 5500, "to extended");
    assert.equal(pc.isAdjusted, true);
    assert.equal(pc.transitionId, "T1");
  });

  test("incoming clip: display.from pulled back, trim compensated", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("B", 5000, 10000, 2000, 12000);

    const pc = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 4500,
      overlapEnd: 5500,
      outgoingClipId: "A",
      incomingClipId: "B",
    });

    assert.equal(pc.display.from, 4500, "from pulled back");
    assert.equal(pc.display.to, 10000, "to unchanged");
    assert.equal(pc.trim.from, 1500, "trim.from compensated (2000 - 500)");
    assert.equal(pc.isAdjusted, true);
  });

  test("clip not involved in transition: no adjustment", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("C", 10000, 15000, 3000, 18000);

    const pc = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 4500,
      overlapEnd: 5500,
      outgoingClipId: "A",
      incomingClipId: "B",
    });

    assert.equal(pc.isAdjusted, false, "not adjusted");
    assert.equal(pc.transitionId, null);
  });

  test("incoming clip: trim.from does not go below 0", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("B", 5000, 10000, 100, 12000);

    const pc = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 4500,
      overlapEnd: 5500,
      outgoingClipId: "A",
      incomingClipId: "B",
    });

    assert.ok(pc.trim.from >= 0, "trim.from >= 0");
  });

  test("different transition IDs produce different cache entries", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc1 = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 4500,
      overlapEnd: 5500,
      outgoingClipId: "A",
      incomingClipId: "B",
    });
    const pc2 = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T2",
      overlapStart: 4000,
      overlapEnd: 6000,
      outgoingClipId: "A",
      incomingClipId: "C",
    });

    assert.notEqual(pc1, pc2, "different transition = different cache entry");
    assert.equal(pc1.transitionId, "T1");
    assert.equal(pc2.transitionId, "T2");
  });
});

// ── Source Time Tests ───────────────────────────────────────────

describe("presentationSourceTime", () => {
  test("1x playback: source time tracks elapsed", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);
    const pc = cache.get({ clip, revision: 1 }, 0);

    const st = presentationSourceTime(pc, 1000);
    assertApprox(st, 1000, 0.01, "source time at 1s");
  });

  test("0.5x playback: source time advances slower", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000, "video", 0.5);
    const pc = cache.get({ clip, revision: 1 }, 0);

    const st = presentationSourceTime(pc, 1000);
    assertApprox(st, 500, 0.01, "source time at 0.5x");
  });

  test("adjusted clip: source time uses adjusted display", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("B", 5000, 10000, 2000, 12000);
    const pc = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 4500,
      overlapEnd: 5500,
      outgoingClipId: "A",
      incomingClipId: "B",
    });

    // adjusted display.from = 4500, adjusted trim.from = 1500
    // at timeMs=5000: elapsed = 5000-4500 = 500ms
    // sourceTime = 1500 + 500*1 = 2000ms = 2.0s
    const st = presentationSourceTime(pc, 5000);
    assertApprox(st, 2000, 0.01, "adjusted source time");
  });
});

// ── Revision Tracking Tests ─────────────────────────────────────

describe("revision tracking", () => {
  test("sourceRevision matches the clip revision used", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc1 = cache.get({ clip, revision: 5 }, 0);
    assert.equal(pc1.sourceRevision, 5);

    const pc2 = cache.get({ clip, revision: 10 }, 0);
    assert.equal(pc2.sourceRevision, 10);
  });

  test("overlapRevision matches the value used", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 5000, 0, 8000);

    const pc1 = cache.get({ clip, revision: 1 }, 3);
    assert.equal(pc1.overlapRevision, 3);

    const pc2 = cache.get({ clip, revision: 1 }, 7);
    assert.equal(pc2.overlapRevision, 7);
  });
});

// ── Edge Cases ──────────────────────────────────────────────────

describe("edge cases", () => {
  test("outgoing clip already covers overlap: no extension", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("A", 0, 10000, 0, 12000);

    const pc = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 9500,
      overlapEnd: 10000, // overlap.end = display.to → no extension
      outgoingClipId: "A",
      incomingClipId: "B",
    });

    assert.equal(pc.display.to, 10000, "no extension");
  });

  test("incoming clip already covers overlap: no adjustment", () => {
    const cache = createPresentationClipCache();
    const clip = makeClipRef("B", 4000, 10000, 2000, 12000);

    const pc = cache.get({ clip, revision: 1 }, 0, {
      transitionId: "T1",
      overlapStart: 4500,
      overlapEnd: 5500,
      outgoingClipId: "A",
      incomingClipId: "B",
    });

    assert.equal(pc.display.from, 4000, "no adjustment");
    assert.equal(pc.trim.from, 2000, "trim unchanged");
  });

  test("cache with many clips: O(1) lookup", () => {
    const cache = createPresentationClipCache();
    const clips = Array.from({ length: 100 }, (_, i) =>
      makeClipRef(`C${i}`, i * 1000, (i + 1) * 1000, i * 1000, (i + 1) * 1000),
    );

    for (const clip of clips) {
      cache.get({ clip, revision: 1 }, 0);
    }
    assert.equal(cache.size, 100);

    // Lookup should be fast
    const start = performance.now();
    for (const clip of clips) {
      cache.get({ clip, revision: 1 }, 0);
    }
    const elapsed = performance.now() - start;
    assert.ok(elapsed < 10, `100 cache lookups in ${elapsed.toFixed(2)}ms`);
  });
});
