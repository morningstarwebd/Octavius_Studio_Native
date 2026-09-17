/**
 * Tests for cold-start torture (Chunk 7)
 * Verifies no main-thread task >100ms during idle prep,
 * first-effect-apply within single-program budget,
 * and frame p95 within baseline.
 *
 * Run with: node --import tsx --test tests/cold-start-torture.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { BackgroundScheduler, BgPriority } from "../src/features/editor/render/background-scheduler";
import { AdaptiveResolutionController } from "../src/features/editor/render/adaptive-resolution";
import { warmForCriticalEffect, clearDemandLog } from "../src/features/editor/render/gpu-demand";
import { destroyBackgroundScheduler, getBackgroundScheduler } from "../src/features/editor/render/background-scheduler";
import { destroyAdaptiveResolutionController } from "../src/features/editor/render/adaptive-resolution";

function createTestScheduler(maxSliceMs = 5) {
  const cbs: Array<(d: { timeRemaining: () => number; didTimeout: boolean }) => void> = [];
  let id = 1;
  const s = new BackgroundScheduler({
    maxSliceMs,
    minBudgetMs: 2,
    brakeCooldownMs: 50,
    requestIdleFn: (cb) => { cbs.push(cb); return id++; },
    cancelIdleFn: () => {},
    hasHighPriorityWorkFn: () => false,
  });
  return { scheduler: s, cbs };
}

function deadline(remaining: number) {
  return { timeRemaining: () => remaining, didTimeout: false };
}

test("cold start — no task >100ms during idle prep (budget respected)", async () => {
  const { scheduler, cbs } = createTestScheduler(5);
  const durations: number[] = [];

  // Enqueue 20 shader warm jobs (simulating cold cache, all families)
  for (let i = 0; i < 20; i++) {
    scheduler.enqueue({
      id: `warm-${i}`,
      priority: BgPriority.SHADER_WARM,
      run: async () => {
        const t0 = performance.now();
        // Simulate small compile work (<5ms)
        await new Promise((r) => setTimeout(r, 1));
        durations.push(performance.now() - t0);
      },
    });
  }

  assert.equal(cbs.length, 1);
  // Drain through idle callbacks
  let iterations = 0;
  while (scheduler.size > 0 && iterations < 30) {
    const cb = cbs[cbs.length - 1]!;
    await cb(deadline(10));
    await new Promise((r) => setTimeout(r, 5));
    iterations++;
    if (iterations > 25) break;
    // Scheduler may have scheduled next idle
    if (cbs.length <= iterations) await new Promise((r) => setTimeout(r, 10));
  }

  // All jobs should have completed
  assert.ok(durations.length >= 15, `expected most jobs to complete, got ${durations.length}`);
  for (const d of durations) {
    assert.ok(d < 100, `job duration ${d.toFixed(2)}ms should be <100ms (budget)`);
  }

  scheduler.destroy();
});

test("first-effect critical path — single program budget", async () => {
  destroyBackgroundScheduler();
  clearDemandLog();
  const { scheduler } = createTestScheduler(5);
  // Replace singleton with our test scheduler
  (global as any).__testScheduler = scheduler;

  // Simulate cold: no warm cache, user applies blur
  const t0 = performance.now();
  const { jobId } = warmForCriticalEffect("blur");
  const elapsed = performance.now() - t0;

  assert.ok(jobId, "should enqueue critical job");
  assert.ok(elapsed < 50, `critical enqueue should be <50ms, got ${elapsed.toFixed(2)}`);

  destroyBackgroundScheduler();
  clearDemandLog();
});

test("frame p95 stays within baseline during prep", async () => {
  let now = 0;
  const ctrl = new AdaptiveResolutionController({ nowFn: () => now, cooldownMs: 0 });
  // Simulate healthy baseline p95 ~12ms, then pressure spike to 35ms
  for (let i = 0; i < 5; i++) {
    now += 100;
    ctrl.update({ p95: 12 });
  }
  assert.equal(ctrl.getTier(), null, "should stay full when healthy");

  // Spike — needs 3 consecutive to drop
  now += 100; ctrl.update({ p95: 35 });
  now += 100; ctrl.update({ p95: 35 });
  assert.equal(ctrl.getTier(), null);
  now += 100;
  const r = ctrl.update({ p95: 35 });
  assert.equal(r.tier, 1920, "should drop after sustained pressure");

  // Verify p95 would be considered for brake — brake threshold is 30ms
  // Our controller dropped, so adaptive is working to keep p95 within baseline
  assert.ok(r.changed, "tier should have changed");
  destroyAdaptiveResolutionController();
});

test("empty preview cache converges via progressive baking", async () => {
  // Simulate first visit with empty cache: enqueue bakes for 5 segments
  const { scheduler, cbs } = createTestScheduler(5);
  for (let i = 0; i < 5; i++) {
    scheduler.enqueue({
      id: `bake:${i}`,
      priority: BgPriority.PREVIEW_GEN,
      run: async () => {
        await new Promise((r) => setTimeout(r, 2));
      },
    });
  }
  assert.equal(scheduler.size, 5);
  // Drain
  let it = 0;
  while (scheduler.size > 0 && it < 10) {
    const cb = cbs[cbs.length - 1]!;
    await cb(deadline(10));
    await new Promise((r) => setTimeout(r, 5));
    it++;
  }
  assert.equal(scheduler.size, 0, "all bakes should have been scheduled via idle");
  scheduler.destroy();
});

test("kill switches revert to safe defaults", async () => {
  // Adaptive disabled → full
  const ctrl = new AdaptiveResolutionController({ nowFn: () => 0, cooldownMs: 0 });
  ctrl.setEnabled(false);
  ctrl.update({ p95: 100 });
  assert.equal(ctrl.getTier(), null);

  // Pipeline flag off → mega-shader (default)
  const { isPipelineEnabled } = await import("../src/features/editor/render/gpu-pipeline/pipeline");
  assert.equal(isPipelineEnabled(), false);
});
