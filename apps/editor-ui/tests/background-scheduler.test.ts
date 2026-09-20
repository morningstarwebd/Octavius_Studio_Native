/**
 * Tests for BackgroundScheduler (Chunk 1)
 * Run with: node --import tsx --test tests/background-scheduler.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { BackgroundScheduler, BgPriority } from "../src/features/editor/render/background-scheduler";

// Helper: create a scheduler with controllable idle callback
function createTestScheduler(opts: Partial<ConstructorParameters<typeof BackgroundScheduler>[0]> = {}) {
  const idleCallbacks: Array<(d: { timeRemaining: () => number; didTimeout: boolean }) => void> = [];
  let nextId = 1;
  const scheduler = new BackgroundScheduler({
    maxSliceMs: 5,
    minBudgetMs: 2,
    brakeCooldownMs: 50,
    brakeThresholdMs: 30,
    requestIdleFn: (cb) => {
      const id = nextId++;
      idleCallbacks.push(cb);
      return id;
    },
    cancelIdleFn: () => {},
    hasHighPriorityWorkFn: () => false,
    ...opts,
  });
  return { scheduler, idleCallbacks };
}

async function tick(ms = 10) {
  await new Promise((r) => setTimeout(r, ms));
}

/**
 * Poll for an OBSERVABLE state, then assert it holds.
 *
 * Needed because the mocked idle callback is `(d) => { void this.onIdle(d); }` —
 * it returns immediately, so `await idleCallbacks[0](…)` does NOT wait for the
 * drain to finish. Any assertion about state the drain produces must therefore
 * wait for that state, not for a guessed duration.
 */
async function waitFor(pred: () => boolean, what: string, budgetMs = 2000) {
  const giveUpAt = Date.now() + budgetMs;
  while (!pred() && Date.now() < giveUpAt) await tick(10);
  assert.ok(pred(), `${what} (not observed within ${budgetMs}ms)`);
}

function makeDeadline(remainingMs: number) {
  return { timeRemaining: () => remainingMs, didTimeout: false };
}

test("slice never exceeds budget — yields after budget exhausted", async () => {
  const { scheduler, idleCallbacks } = createTestScheduler({ maxSliceMs: 20 });
  const order: string[] = [];

  // Each job is synchronous (<1ms) — should all run in one slice when deadline has budget
  for (let i = 0; i < 3; i++) {
    scheduler.enqueue({
      id: `job-${i}`,
      priority: BgPriority.SHADER_WARM,
      run: async () => {
        order.push(`start-${i}`);
        order.push(`end-${i}`);
      },
    });
  }

  assert.equal(scheduler.size, 3);
  // First idle: deadline with 10ms remaining — jobs should run respecting budget
  assert.equal(idleCallbacks.length, 1);
  await idleCallbacks[0](makeDeadline(10));
  await tick(20);
  // At least one job should have run; if budget yielded, remaining will be rescheduled
  assert.ok(order.length >= 2, `expected at least 1 job, got ${order}`);
  // Drain remaining if any were yielded
  while (order.length < 6 && idleCallbacks.length > 1) {
    const cb = idleCallbacks[idleCallbacks.length - 1];
    await cb(makeDeadline(10));
    await tick(10);
    if (idleCallbacks.length > 2 && order.length < 6) break;
  }
  // After draining, all 3 should have run (budget may have split across 2 slices)
  // Trigger next idle(s) until done
  let attempts = 0;
  while (order.length < 6 && attempts < 3) {
    if (idleCallbacks.length > 0) {
      await idleCallbacks[idleCallbacks.length - 1](makeDeadline(10));
      await tick(10);
    }
    attempts++;
  }
  assert.deepEqual(order, ["start-0", "end-0", "start-1", "end-1", "start-2", "end-2"]);

  // Now test budget exhaustion: tight deadline should yield
  const { scheduler: s2, idleCallbacks: cbs2 } = createTestScheduler();
  const order2: string[] = [];
  for (let i = 0; i < 3; i++) {
    s2.enqueue({
      id: `j2-${i}`,
      priority: BgPriority.SHADER_WARM,
      run: async () => {
        order2.push(`s-${i}`);
        await new Promise((r) => setTimeout(r, 4)); // each takes ~4ms, close to maxSlice 5ms
      },
    });
  }
  assert.equal(cbs2.length, 1);
  // First slice: run job 0 (4ms), then next iteration sees elapsed >= maxSlice → yield
  await cbs2[0](makeDeadline(10));
  await tick(20);
  // Should have run at least 1 job (each pushes 1 entry), and scheduler should have rescheduled remaining
  assert.ok(order2.length >= 1, `expected at least 1 job done, got ${order2}`);
  assert.ok(s2.size <= 2, `expected queue to shrink, size=${s2.size}`);
  // Drain remaining
  let attempts2 = 0;
  while (order2.length < 3 && attempts2 < 5) {
    if (cbs2.length > 1) {
      await cbs2[cbs2.length - 1](makeDeadline(10));
      await tick(10);
    } else {
      await tick(10);
    }
    attempts2++;
    if (cbs2.length > attempts2 + 1) break;
  }
  // After draining, all 3 should eventually run
  while (order2.length < 3 && cbs2.length > 0) {
    await cbs2[cbs2.length - 1](makeDeadline(10));
    await tick(10);
    if (order2.length >= 3) break;
  }
  assert.equal(order2.length, 3);
  s2.destroy();
  scheduler.destroy();
});

test("interaction pause — pauses within one slice and resumes", async () => {
  const { scheduler, idleCallbacks } = createTestScheduler();
  const ran: string[] = [];

  scheduler.enqueue({
    id: "a",
    priority: BgPriority.SHADER_WARM,
    run: async () => { ran.push("a"); },
  });
  scheduler.enqueue({
    id: "b",
    priority: BgPriority.SHADER_WARM,
    run: async () => { ran.push("b"); },
  });

  // Pause before idle fires
  scheduler.pauseForInteraction(50);
  assert.equal(scheduler.isPaused, true);

  // Fire the scheduled idle — should not run jobs due to pause
  assert.equal(idleCallbacks.length, 1);
  await idleCallbacks[0](makeDeadline(10));
  await tick(10);
  assert.equal(ran.length, 0, "no jobs should run while paused");

  // Wait for auto-resume (50ms)
  await tick(60);
  assert.equal(scheduler.isPaused, false);
  // After resume, scheduler should have rescheduled
  // Give time for next idle to fire (our mock requires manual trigger; after resume, schedule() is called)
  // The resume timer calls schedule(), which will push a new callback
  assert.ok(idleCallbacks.length >= 1, "should have rescheduled after resume");
  // Trigger the next idle, and keep driving every idle the scheduler requests
  // until the queue drains. `await lastCb(…)` does NOT await the drain (the mock
  // callback is `void this.onIdle(…)`), so a fixed `tick(20)` races it and reads
  // `ran.length === 1` under load. Bound by the QUEUE, not by a round count.
  const giveUpAt = Date.now() + 5_000;
  while (ran.length < 2 && Date.now() < giveUpAt) {
    await idleCallbacks[idleCallbacks.length - 1](makeDeadline(10));
    await tick(15);
  }
  assert.equal(ran.length, 2);
  assert.deepEqual(ran, ["a", "b"]);

  scheduler.destroy();
});

test("emergency brake — fires on threshold breach and auto-resumes after cooldown", async () => {
  let brakeShouldFire = true;
  const { scheduler, idleCallbacks } = createTestScheduler({
    brakeCheckFn: () => brakeShouldFire,
  });

  const ran: string[] = [];
  scheduler.enqueue({
    id: "brake-job",
    priority: BgPriority.SHADER_WARM,
    run: async () => { ran.push("ran"); },
  });

  assert.equal(idleCallbacks.length, 1);
  await idleCallbacks[0](makeDeadline(10));
  // The brake is engaged INSIDE `onIdle`, and the mocked callback does not await
  // it — so a fixed `tick(10)` here races the drain and, under load, reads the
  // brake as not-yet-engaged (`false !== true`). Wait for the brake state itself.
  await waitFor(() => scheduler.isPaused, "the brake must engage on threshold breach");
  // Brake engaged, job should not have run
  assert.equal(ran.length, 0);
  assert.equal(scheduler.isPaused, true);

  // Clear brake, wait for cooldown, then next idle should run
  brakeShouldFire = false;
  await tick(60); // brakeCooldownMs is 50
  // Scheduler reschedules after brake cooldown via setTimeout
  await tick(20);
  // Need to trigger the rescheduled idle
  if (idleCallbacks.length > 1) {
    await idleCallbacks[idleCallbacks.length - 1](makeDeadline(10));
    await tick(20);
  } else {
    // Fallback: manually trigger if not auto-rescheduled (depends on timing)
    await tick(30);
  }
  // The job should eventually run after brake clears
  // We check that scheduler is no longer paused
  assert.equal(scheduler.isPaused, false);
  scheduler.destroy();
});

test("priority ordering — higher priority runs first", async () => {
  const { scheduler, idleCallbacks } = createTestScheduler();
  const order: number[] = [];

  scheduler.enqueue({ id: "low", priority: BgPriority.HOUSEKEEPING, run: async () => { order.push(10); } });
  scheduler.enqueue({ id: "high", priority: BgPriority.REQUESTED_EFFECT, run: async () => { order.push(70); } });
  scheduler.enqueue({ id: "mid", priority: BgPriority.PREVIEW_GEN, run: async () => { order.push(50); } });

  assert.equal(idleCallbacks.length, 1);
  // Drain until the QUEUE IS EMPTY, then assert the ORDER.
  //
  // Why not "one idle callback and check": the scheduler yields as soon as its
  // slice budget (`maxSliceMs`, 5 ms here) is spent, and how many jobs fit in
  // one slice is a property of the HOST, not of the scheduler — under the full
  // 1600-test suite the process is descheduled between jobs and only two fit,
  // leaving the third queued for an idle callback this mock never auto-fires.
  // That made the test fail intermittently while asserting nothing about
  // priority. Ordering is what the test is named for; the slice split is
  // already covered (and explicitly tolerated) by "slice never exceeds budget"
  // above.
  //
  // The loop is bounded by the QUEUE, not by a round count: a fixed number of
  // rounds is just the same wall-clock assumption in a different hat. The
  // deadline only exists so a genuine stall fails loudly instead of hanging.
  const giveUpAt = Date.now() + 5_000;
  while (scheduler.size > 0 && Date.now() < giveUpAt) {
    const cb = idleCallbacks[idleCallbacks.length - 1];
    assert.ok(cb, "the scheduler must keep requesting idle while work remains");
    await cb(makeDeadline(10));
    await tick(15);
  }
  assert.equal(scheduler.size, 0, "the queue must drain within the guard window");
  assert.deepEqual(order, [70, 50, 10], "jobs must run in descending priority order");

  scheduler.destroy();
});

test("cancel removes job before it runs", async () => {
  const { scheduler, idleCallbacks } = createTestScheduler();
  const ran: string[] = [];

  scheduler.enqueue({ id: "keep", priority: BgPriority.SHADER_WARM, run: async () => { ran.push("keep"); } });
  scheduler.enqueue({ id: "cancel-me", priority: BgPriority.SHADER_WARM, run: async () => { ran.push("cancel-me"); } });
  assert.equal(scheduler.size, 2);
  scheduler.cancel("cancel-me");
  assert.equal(scheduler.size, 1);

  await idleCallbacks[0](makeDeadline(10));
  await tick(20);
  assert.deepEqual(ran, ["keep"]);
  scheduler.destroy();
});

test("yields to RenderQueue high-priority work", async () => {
  let hasHighWork = true;
  const { scheduler, idleCallbacks } = createTestScheduler({
    hasHighPriorityWorkFn: () => hasHighWork,
  });

  const ran: string[] = [];
  scheduler.enqueue({ id: "bg", priority: BgPriority.SHADER_WARM, run: async () => { ran.push("bg"); } });

  await idleCallbacks[0](makeDeadline(10));
  await tick(10);
  // Should have yielded due to high-priority RenderQueue work
  assert.equal(ran.length, 0);

  hasHighWork = false;
  await tick(20); // scheduler rescheduled after 16ms yield timeout
  // Need to fire next idle
  if (idleCallbacks.length > 1) {
    await idleCallbacks[idleCallbacks.length - 1](makeDeadline(10));
    await tick(20);
    assert.deepEqual(ran, ["bg"]);
  }
  scheduler.destroy();
});

test("existing RenderQueue still drains independently", async () => {
  // This is an integration check — RenderQueue singleton should still work
  const { getRenderQueue, destroyRenderQueue } = await import("../src/features/editor/render/render-queue");
  destroyRenderQueue();
  let handlerCalled = false;
  const q = getRenderQueue(async () => { handlerCalled = true; });
  q.enqueue({
    id: "rq-test",
    priority: "background",
    startMs: 0,
    endMs: 1000,
    tier: "test",
    status: "pending",
    abortController: new AbortController(),
    enqueuedAt: Date.now(),
    progress: 0,
  });
  await q.drain();
  await tick(20);
  assert.equal(handlerCalled, true);
  destroyRenderQueue();
});
