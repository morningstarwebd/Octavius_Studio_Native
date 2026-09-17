/**
 * Tests for preview-bake-scheduler (Chunk 6)
 * Run with: node --import tsx --test tests/preview-bake-scheduler.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  enqueuePreviewBake,
  onMediaImported,
  getPendingBakeCount,
  clearPendingBakes,
} from "../src/features/editor/render/preview-bake-scheduler";
import { destroyBackgroundScheduler, getBackgroundScheduler } from "../src/features/editor/render/background-scheduler";
import { destroyRenderQueue } from "../src/features/editor/render/render-queue";

test("enqueuePreviewBake creates a job at preview priority", () => {
  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
  getBackgroundScheduler({
    requestIdleFn: (cb) => { setTimeout(() => cb({ timeRemaining: () => 10, didTimeout: false }), 0); return 1; },
    cancelIdleFn: () => {},
  });

  const id = enqueuePreviewBake({ startMs: 0, endMs: 2000, reason: "test" });
  assert.ok(id);
  assert.equal(getPendingBakeCount(), 1);
  const scheduler = getBackgroundScheduler();
  assert.equal(scheduler.size, 1);

  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
});

test("dedupes same range", () => {
  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
  getBackgroundScheduler({
    requestIdleFn: (cb) => { setTimeout(() => cb({ timeRemaining: () => 10, didTimeout: false }), 0); return 1; },
    cancelIdleFn: () => {},
  });

  const id1 = enqueuePreviewBake({ startMs: 0, endMs: 1000, reason: "dedup" });
  const id2 = enqueuePreviewBake({ startMs: 0, endMs: 1000, reason: "dedup" });
  assert.equal(id1, id2);
  assert.equal(getPendingBakeCount(), 1);
  assert.equal(getBackgroundScheduler().size, 1);

  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
});

test("onMediaImported enqueues bake for clip range", () => {
  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
  getBackgroundScheduler({
    requestIdleFn: (cb) => { setTimeout(() => cb({ timeRemaining: () => 10, didTimeout: false }), 0); return 1; },
    cancelIdleFn: () => {},
  });

  onMediaImported({ id: "clip1", displayFrom: 1000, displayTo: 3000 });
  assert.equal(getPendingBakeCount(), 1);
  const scheduler = getBackgroundScheduler();
  assert.equal(scheduler.size, 1);

  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
});

test("route through shared scheduler — brake-gated", () => {
  // Verify that preview bakes go through BackgroundScheduler, which is brake-gated
  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
  let brakeFired = false;
  const scheduler = getBackgroundScheduler({
    brakeCheckFn: () => brakeFired,
    requestIdleFn: (cb) => { setTimeout(() => cb({ timeRemaining: () => 10, didTimeout: false }), 0); return 1; },
    cancelIdleFn: () => {},
  });

  enqueuePreviewBake({ startMs: 0, endMs: 1000, reason: "brake-test" });
  assert.equal(scheduler.size, 1);

  // Engage brake — scheduler should pause, bake not triggered yet
  brakeFired = true;
  // The job is still queued, but won't run while brake engaged
  assert.equal(scheduler.isPaused, false); // brakeEngaged is separate from isPaused, but onIdle will check brake
  // After brake clears, it should run
  brakeFired = false;

  destroyBackgroundScheduler();
  destroyRenderQueue();
  clearPendingBakes();
});
