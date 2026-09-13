/**
 * Tests for the Texture State Machine.
 *
 * Run with: node --import tsx --test tests/transitions/golden/texture-state-machine.test.ts
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
  createTextureStateMachine,
  type TextureSlot,
} from "../../../src/features/editor/engine/texture-state-machine";

// ── Helpers ─────────────────────────────────────────────────────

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

/** Create a mock HTMLVideoElement */
function mockVideo(currentTime = 0, readyState = 2): HTMLVideoElement {
  return {
    currentTime,
    readyState,
    seeking: false,
  } as unknown as HTMLVideoElement;
}

const defaultConfig = { fps: 30 };

// ── Initial State Tests ─────────────────────────────────────────

describe("initial state", () => {
  test("both slots start idle", () => {
    const sm = createTextureStateMachine(defaultConfig);
    assert.equal(sm.outgoing.state, "idle");
    assert.equal(sm.incoming.state, "idle");
  });

  test("not renderable initially", () => {
    const sm = createTextureStateMachine(defaultConfig);
    assert.equal(sm.canRender, false);
  });

  test("no first frame initially", () => {
    const sm = createTextureStateMachine(defaultConfig);
    assert.equal(sm.hasRenderedFirstFrame, false);
  });

  test("initial slot has zero values", () => {
    const sm = createTextureStateMachine(defaultConfig);
    assert.equal(sm.outgoing.targetTime, 0);
    assert.equal(sm.outgoing.actualTime, 0);
    assert.equal(sm.outgoing.drift, 0);
    assert.equal(sm.outgoing.usable, false);
    assert.equal(sm.outgoing.seekCount, 0);
    assert.equal(sm.outgoing.renderCount, 0);
  });
});

// ── State Transitions ───────────────────────────────────────────

describe("state transitions", () => {
  test("idle → loaded via onLoaded", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    assert.equal(sm.outgoing.state, "loaded");
    assert.equal(sm.incoming.state, "idle");
  });

  test("loaded → seeking on seekTo (large drift)", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    const video = mockVideo(0, 2);
    const sought = sm.seekTo("outgoing", 5, video);
    assert.equal(sought, true);
    assert.equal(sm.outgoing.state, "seeking");
  });

  test("seeking → ready on onSeeked", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    const video = mockVideo(0, 2);
    sm.seekTo("outgoing", 5, video);
    sm.onSeeked("outgoing", mockVideo(5, 2));
    assert.equal(sm.outgoing.state, "ready");
  });

  test("ready → seeking on new seekTo", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    const video = mockVideo(0, 2);
    sm.seekTo("outgoing", 5, video);
    sm.onSeeked("outgoing", mockVideo(5, 2));
    assert.equal(sm.outgoing.state, "ready");

    // New seek
    const video2 = mockVideo(5, 2);
    sm.seekTo("outgoing", 10, video2);
    assert.equal(sm.outgoing.state, "seeking");
  });

  test("any state → idle on reset", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.reset();
    assert.equal(sm.outgoing.state, "idle");
    assert.equal(sm.incoming.state, "idle");
  });
});

// ── Seek Threshold Tests ────────────────────────────────────────

describe("seek threshold", () => {
  test("small drift: no seek issued", () => {
    const sm = createTextureStateMachine({ fps: 30 });
    sm.onLoaded("outgoing");
    // drift = |4.99 - 5.0| = 0.01s, threshold = 16.67ms = 0.01667s
    const video = mockVideo(4.99, 2);
    const sought = sm.seekTo("outgoing", 5.0, video);
    assert.equal(sought, false, "should not seek");
    assert.equal(sm.outgoing.state, "ready", "should be ready immediately");
  });

  test("large drift: seek issued", () => {
    const sm = createTextureStateMachine({ fps: 30 });
    sm.onLoaded("outgoing");
    // drift = |4.5 - 5.0| = 0.5s, threshold = 0.01667s
    const video = mockVideo(4.5, 2);
    const sought = sm.seekTo("outgoing", 5.0, video);
    assert.equal(sought, true, "should seek");
    assert.equal(sm.outgoing.state, "seeking");
  });

  test("60fps: tighter threshold", () => {
    const sm = createTextureStateMachine({ fps: 60 });
    sm.onLoaded("outgoing");
    // threshold = (1000/60)/2/1000 = 0.00833s
    // drift = |4.995 - 5.0| = 0.005s < 0.00833 → no seek
    const video = mockVideo(4.995, 2);
    const sought = sm.seekTo("outgoing", 5.0, video);
    assert.equal(sought, false, "60fps: no seek within threshold");
  });

  test("60fps: just outside threshold triggers seek", () => {
    const sm = createTextureStateMachine({ fps: 60 });
    sm.onLoaded("outgoing");
    // drift = |4.99 - 5.0| = 0.01s > 0.00833 → seek
    const video = mockVideo(4.99, 2);
    const sought = sm.seekTo("outgoing", 5.0, video);
    assert.equal(sought, true, "60fps: seek outside threshold");
  });

  test("loaded state: drift=0 skips seek", () => {
    const sm = createTextureStateMachine({ fps: 30 });
    sm.onLoaded("outgoing");
    // drift = 0, within threshold → no seek needed
    const video = mockVideo(5.0, 2);
    const sought = sm.seekTo("outgoing", 5.0, video);
    assert.equal(sought, false, "drift=0: no seek needed");
    assert.equal(sm.outgoing.state, "ready", "should be ready immediately");
  });
});

// ── canRender Tests ─────────────────────────────────────────────

describe("canRender", () => {
  test("canRender when both slots are ready", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.seekTo("incoming", 5, mockVideo(0, 2));
    sm.onSeeked("outgoing", mockVideo(5, 2));
    sm.onSeeked("incoming", mockVideo(5, 2));
    assert.equal(sm.canRender, true);
  });

  test("canRender when both slots are loaded (first frame)", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    assert.equal(sm.canRender, true, "both loaded = can render first frame");
  });

  test("cannot render when one slot is idle", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    assert.equal(sm.canRender, false);
  });

  test("cannot render when one slot is seeking", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    assert.equal(sm.outgoing.state, "seeking");
    assert.equal(sm.canRender, false);
  });
});

// ── Usability Tests ─────────────────────────────────────────────

describe("usable flag", () => {
  test("ready slot is usable", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.onSeeked("outgoing", mockVideo(5, 2));
    assert.equal(sm.outgoing.usable, true);
  });

  test("loaded slot (first frame) is usable", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    assert.equal(sm.outgoing.usable, true, "loaded = usable for first frame");
  });

  test("seeking slot is not usable", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    assert.equal(sm.outgoing.usable, false);
  });

  test("idle slot is not usable", () => {
    const sm = createTextureStateMachine(defaultConfig);
    assert.equal(sm.outgoing.usable, false);
  });
});

// ── Drift Tracking Tests ────────────────────────────────────────

describe("drift tracking", () => {
  test("drift updates after seekTo", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(4.5, 2));
    assertApprox(sm.outgoing.drift, 0.5, 0.01, "drift after seekTo");
  });

  test("drift updates after onSeeked", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.onSeeked("outgoing", mockVideo(4.99, 2));
    assertApprox(sm.outgoing.drift, 0.01, 0.001, "drift after seeked");
  });

  test("targetTime tracks the latest seek request", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    assert.equal(sm.outgoing.targetTime, 5);
    sm.seekTo("outgoing", 10, mockVideo(5, 2));
    assert.equal(sm.outgoing.targetTime, 10);
  });
});

// ── Render Count Tests ──────────────────────────────────────────

describe("render count", () => {
  test("onRendered increments count", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onRendered("outgoing");
    sm.onRendered("outgoing");
    assert.equal(sm.outgoing.renderCount, 2);
  });

  test("hasRenderedFirstFrame requires both slots", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    sm.onRendered("outgoing");
    assert.equal(sm.hasRenderedFirstFrame, false, "only outgoing rendered");
    sm.onRendered("incoming");
    assert.equal(sm.hasRenderedFirstFrame, true, "both rendered");
  });
});

// ── Diagnostics Tests ───────────────────────────────────────────

describe("diagnostics", () => {
  test("snapshot returns current state", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    const snap = sm.snapshot();
    assert.equal(snap.outgoing.state, "seeking");
    assert.equal(snap.incoming.state, "loaded");
    assert.equal(snap.canRender, false);
  });

  test("snapshot is independent of further changes", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    const snap1 = sm.snapshot();
    sm.onLoaded("incoming");
    const snap2 = sm.snapshot();
    assert.equal(snap1.incoming.state, "idle", "snap1 unchanged");
    assert.equal(snap2.incoming.state, "loaded", "snap2 updated");
  });

  test("seekCount tracks total seeks", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.seekTo("outgoing", 10, mockVideo(5, 2));
    sm.seekTo("outgoing", 15, mockVideo(10, 2));
    assert.equal(sm.outgoing.seekCount, 3);
  });
});

// ── Reset Tests ─────────────────────────────────────────────────

describe("reset", () => {
  test("reset clears all state", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.onSeeked("outgoing", mockVideo(5, 2));
    sm.onRendered("outgoing");
    sm.onRendered("incoming");

    sm.reset();
    assert.equal(sm.outgoing.state, "idle");
    assert.equal(sm.incoming.state, "idle");
    assert.equal(sm.canRender, false);
    assert.equal(sm.hasRenderedFirstFrame, false);
    assert.equal(sm.outgoing.seekCount, 0);
    assert.equal(sm.outgoing.renderCount, 0);
  });
});

// ── Multi-Seek Race Condition Tests ─────────────────────────────

describe("rapid seeks", () => {
  test("rapid seeks: only latest target is used", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    // Issue multiple seeks without waiting for seeked
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.seekTo("outgoing", 10, mockVideo(5, 2));
    sm.seekTo("outgoing", 15, mockVideo(10, 2));
    assert.equal(sm.outgoing.targetTime, 15, "latest target");
    assert.equal(sm.outgoing.state, "seeking");
    // Seek count includes all seeks
    assert.equal(sm.outgoing.seekCount, 3);
  });

  test("seeked after rapid seeks: transitions to ready", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.seekTo("outgoing", 15, mockVideo(5, 2));
    // Simulate seeked at the final target
    sm.onSeeked("outgoing", mockVideo(15, 2));
    assert.equal(sm.outgoing.state, "ready");
  });
});

// ── Edge Cases ──────────────────────────────────────────────────

describe("edge cases", () => {
  test("onLoaded on already-loaded slot: no-op", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("outgoing"); // second call
    assert.equal(sm.outgoing.state, "loaded");
  });

  test("onSeeked when not seeking: no-op", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onSeeked("outgoing", mockVideo(5, 2));
    assert.equal(sm.outgoing.state, "loaded", "should stay loaded");
  });

  test("onSeeked with readyState < 2: stays seeking", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    sm.onSeeked("outgoing", mockVideo(5, 0)); // readyState 0
    assert.equal(sm.outgoing.state, "seeking", "should stay seeking");
  });

  test("seekTo from idle: no-op", () => {
    const sm = createTextureStateMachine(defaultConfig);
    const sought = sm.seekTo("outgoing", 5, mockVideo(0, 2));
    assert.equal(sought, false);
    assert.equal(sm.outgoing.state, "idle");
  });

  test("both slots can transition independently", () => {
    const sm = createTextureStateMachine(defaultConfig);
    sm.onLoaded("outgoing");
    sm.onLoaded("incoming");
    sm.seekTo("outgoing", 5, mockVideo(0, 2));
    assert.equal(sm.outgoing.state, "seeking");
    assert.equal(sm.incoming.state, "loaded");
    sm.onSeeked("outgoing", mockVideo(5, 2));
    assert.equal(sm.outgoing.state, "ready");
    assert.equal(sm.incoming.state, "loaded");
  });
});
