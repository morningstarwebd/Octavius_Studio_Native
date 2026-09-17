/**
 * Tests for the background job manager.
 * Run with: node --import tsx --test tests/background-jobs.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  BackgroundJobManager,
  type BackgroundJob,
} from "../src/features/editor/media/storage/background-jobs";

const TERMINAL = new Set(["completed", "failed", "cancelled"]);

/** Poll until the job reaches a terminal state (retained by the manager). */
async function waitForJob(manager: BackgroundJobManager, jobId: string): Promise<BackgroundJob> {
  const start = Date.now();
  for (;;) {
    const job = manager.get(jobId);
    if (job && TERMINAL.has(job.status)) return job;
    if (Date.now() - start > 2000) throw new Error("Timed out waiting for job");
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}

async function waitForStatus(manager: BackgroundJobManager, jobId: string, status: string): Promise<void> {
  const start = Date.now();
  for (;;) {
    if (manager.get(jobId)?.status === status) return;
    if (Date.now() - start > 2000) throw new Error(`Timed out waiting for status ${status}`);
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}

test("runs a queued job to completion and records progress", async () => {
  const manager = new BackgroundJobManager();
  manager.register("persist", {
    run: async (_payload, ctx) => {
      ctx.reportProgress(25);
      ctx.reportProgress(100);
      return { status: "persisted" };
    },
  });

  const jobId = manager.submit("persist", { x: 1 });
  const job = await waitForJob(manager, jobId);

  assert.equal(job.status, "completed");
  assert.equal(job.progress, 100);
  assert.deepEqual(job.result, { status: "persisted" });
});

test("marks jobs failed when the runner throws", async () => {
  const manager = new BackgroundJobManager();
  manager.register("persist", {
    run: async () => {
      throw new Error("disk full");
    },
  });

  const jobId = manager.submit("persist", {});
  const job = await waitForJob(manager, jobId);
  assert.equal(job.status, "failed");
  assert.equal(job.error, "disk full");
});

test("marks jobs failed when no runner is registered", async () => {
  const manager = new BackgroundJobManager();
  const jobId = manager.submit("thumbnail", {});
  const job = await waitForJob(manager, jobId);
  assert.equal(job.status, "failed");
  assert.match(job.error ?? "", /No runner registered/);
});

test("queued jobs run serially", async () => {
  const manager = new BackgroundJobManager();
  const order: string[] = [];
  manager.register("persist", {
    run: async (payload: { id: string }) => {
      order.push(`start:${payload.id}`);
      await new Promise((resolve) => setTimeout(resolve, 10));
      order.push(`end:${payload.id}`);
    },
  });

  const a = manager.submit("persist", { id: "a" });
  const b = manager.submit("persist", { id: "b" });
  await waitForJob(manager, a);
  await waitForJob(manager, b);

  assert.equal(order[0], "start:a");
  assert.equal(order[1], "end:a");
  assert.equal(order[2], "start:b");
  assert.equal(order[3], "end:b");
});

test("cancel removes a queued job", async () => {
  const manager = new BackgroundJobManager();
  let release: () => void = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  manager.register("persist", {
    run: async () => {
      await gate;
      return { ok: true };
    },
  });

  const a = manager.submit("persist", {});
  const b = manager.submit("persist", {});
  await waitForStatus(manager, a, "running");
  assert.equal(manager.get(b)?.status, "queued");

  manager.cancel(b);
  assert.equal(manager.get(b), null);
  assert.equal(manager.all().length, 1);

  release();
  const jobA = await waitForJob(manager, a);
  assert.equal(jobA.status, "completed");
});

test("cancel flags a running job that honours isCancelled", async () => {
  const manager = new BackgroundJobManager();
  manager.register("persist", {
    run: async (_payload, ctx) => {
      await new Promise((resolve) => setTimeout(resolve, 20));
      return { ok: !ctx.isCancelled() };
    },
  });

  const a = manager.submit("persist", {});
  await waitForStatus(manager, a, "running");
  manager.cancel(a);
  const job = await waitForJob(manager, a);
  assert.equal(job.status, "cancelled");
});
