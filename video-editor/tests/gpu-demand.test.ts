/**
 * Tests for gpu-demand (Chunk 5)
 * Run with: node --import tsx --test tests/gpu-demand.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  notifyEffectInterest,
  warmForCriticalEffect,
  familyForKind,
  getDemandLog,
  clearDemandLog,
  DEMAND_PRIORITY,
} from "../src/features/editor/render/gpu-demand";
import { destroyBackgroundScheduler, getBackgroundScheduler } from "../src/features/editor/render/background-scheduler";

test("familyForKind maps effect kinds to families", () => {
  assert.equal(familyForKind("brightness"), "basic");
  assert.equal(familyForKind("gaussian-blur"), "blur");
  assert.equal(familyForKind("unsharp-mask"), "sharpen");
  assert.equal(familyForKind("extract"), "keying");
  assert.equal(familyForKind("crop"), "transform");
  assert.equal(familyForKind("unknown"), null);
});

test("notifyEffectInterest enqueues at correct priority", async () => {
  destroyBackgroundScheduler();
  clearDemandLog();
  const scheduler = getBackgroundScheduler({
    requestIdleFn: (cb) => { setTimeout(() => cb({ timeRemaining: () => 10, didTimeout: false }), 0); return 1; },
    cancelIdleFn: () => {},
  });

  const id = notifyEffectInterest("blur", "hover");
  assert.ok(id, "should return job id");
  assert.equal(scheduler.size, 1);
  const log = getDemandLog();
  assert.equal(log.length, 1);
  assert.equal(log[0]!.family, "blur");
  assert.equal(log[0]!.priority, DEMAND_PRIORITY.hover);

  // Panel opened should be higher priority than hover
  notifyEffectInterest("basic", "panelOpened");
  assert.equal(getDemandLog()[1]!.priority, DEMAND_PRIORITY.panelOpened);
  assert.ok(DEMAND_PRIORITY.panelOpened > DEMAND_PRIORITY.hover);

  destroyBackgroundScheduler();
  clearDemandLog();
});

test("effectApplied has highest demand priority", () => {
  assert.ok(DEMAND_PRIORITY.effectApplied > DEMAND_PRIORITY.panelOpened);
  assert.ok(DEMAND_PRIORITY.panelOpened > DEMAND_PRIORITY.hover);
  destroyBackgroundScheduler();
  clearDemandLog();
  notifyEffectInterest("basic", "effectApplied");
  const log = getDemandLog();
  assert.equal(log[0]!.priority, DEMAND_PRIORITY.effectApplied);
  destroyBackgroundScheduler();
  clearDemandLog();
});

test("warmForCriticalEffect enqueues at critical priority", () => {
  destroyBackgroundScheduler();
  clearDemandLog();
  getBackgroundScheduler({
    requestIdleFn: (cb) => { setTimeout(() => cb({ timeRemaining: () => 10, didTimeout: false }), 0); return 1; },
    cancelIdleFn: () => {},
  });
  const { jobId } = warmForCriticalEffect("blur");
  assert.ok(jobId, "should return job id");
  const log = getDemandLog();
  assert.ok(log.some((e) => e.family === "blur" && e.reason === "effectApplied"));
  destroyBackgroundScheduler();
  clearDemandLog();
});

test("demand log tracks reasons", () => {
  destroyBackgroundScheduler();
  clearDemandLog();
  getBackgroundScheduler({
    requestIdleFn: (cb) => { setTimeout(() => cb({ timeRemaining: () => 10, didTimeout: false }), 0); return 1; },
    cancelIdleFn: () => {},
  });
  notifyEffectInterest("color", "mediaImported");
  const log = getDemandLog();
  assert.equal(log[0]!.reason, "mediaImported");
  destroyBackgroundScheduler();
  clearDemandLog();
});
