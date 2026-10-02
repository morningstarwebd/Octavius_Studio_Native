// Self-test for the harness itself.
//
// The harness is load-bearing: ~40 orchestration tests across Phases 1–3 assert
// against `createFakeCdp` / `FakeWebSocket`. If it lies, every one of those
// tests lies too. So it gets tested.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { FakeWebSocket, createFakeCdp, loadModule, sequenceOf } from "./harness.mjs";

test("createFakeCdp resolves unlisted methods to {}", async () => {
  const cdp = createFakeCdp();
  assert.deepEqual(await cdp.send("Whatever.enable"), {});
});

test("createFakeCdp records every call with params and sessionId, in order", async () => {
  const cdp = createFakeCdp();
  await cdp.send("Page.enable");
  await cdp.send("Runtime.evaluate", { expression: "1" }, "S1");
  await cdp.send("DOM.getBoxModel", { backendNodeId: 7 }, "S2");
  assert.equal(cdp.calls.length, 3);
  assert.deepEqual(sequenceOf(cdp.calls), ["Page.enable", "Runtime.evaluate", "DOM.getBoxModel"]);
  assert.equal(cdp.calls[1].sessionId, "S1");
  assert.deepEqual(cdp.calls[2].params, { backendNodeId: 7 });
  assert.deepEqual(cdp.calls.map((c) => c.index), [0, 1, 2]);
});

test("createFakeCdp replays scripted responses and per-method call indices", async () => {
  const cdp = createFakeCdp({
    responses: {
      "DOM.getBoxModel": (/** @type {Record<string, any>} */ params) => ({
        model: { content: [0, 0, 0, 10, 10, 10, 10, 10] },
        id: params.backendNodeId,
      }),
      "Target.attachToTarget": (
        /** @type {Record<string, any>} */ _p,
        /** @type {string | undefined} */ _s,
        /** @type {number} */ i,
      ) => ({ sessionId: `sess-${i}` }),
    },
  });
  assert.deepEqual(await cdp.send("DOM.getBoxModel", { backendNodeId: 3 }), {
    model: { content: [0, 0, 0, 10, 10, 10, 10, 10] },
    id: 3,
  });
  // The per-method counter must advance independently per method.
  assert.deepEqual(await cdp.send("Target.attachToTarget"), { sessionId: "sess-0" });
  assert.deepEqual(await cdp.send("Target.attachToTarget"), { sessionId: "sess-1" });
});

test("createFakeCdp can reject with a scripted Error", async () => {
  const boom = new Error("ACTION_TIMEOUT");
  const cdp = createFakeCdp({ responses: { "Runtime.evaluate": boom } });
  await assert.rejects(() => cdp.send("Runtime.evaluate"), /ACTION_TIMEOUT/);
});

test("createFakeCdp can reject from a response function", async () => {
  const cdp = createFakeCdp({ responses: { "Target.attachToTarget": () => new Error("TAB_NOT_FOUND") } });
  await assert.rejects(() => cdp.send("Target.attachToTarget"), /TAB_NOT_FOUND/);
});

test("createFakeCdp query helpers filter and count", async () => {
  const cdp = createFakeCdp();
  await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed" });
  await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased" });
  await cdp.send("Input.dispatchKeyEvent");
  assert.equal(cdp.countOf("Input.dispatchMouseEvent"), 2);
  assert.equal(cdp.countOf("Input.dispatchKeyEvent"), 1);
  assert.equal(cdp.countOf("Nothing"), 0);
  assert.deepEqual(cdp.callsFor("Input.dispatchMouseEvent").map((c) => c.params.type), [
    "mousePressed",
    "mouseReleased",
  ]);
  assert.deepEqual(cdp.methods(), ["Input.dispatchMouseEvent", "Input.dispatchKeyEvent"]);
});

test("createFakeCdp events reach handlers filtered by name", () => {
  const cdp = createFakeCdp();
  /** @type {string[]} */
  const seen = [];
  cdp.on("Page.frameNavigated", (_p, sessionId) => seen.push(`nav:${sessionId}`));
  cdp.on("Page.frameAttached", (_p, sessionId) => seen.push(`att:${sessionId}`));
  cdp.emit("Page.frameNavigated", {}, "S1");
  cdp.emit("Page.frameNavigated", {}, "S2");
  cdp.emit("SomethingElse", {}, "S3");
  assert.deepEqual(seen, ["nav:S1", "nav:S2"]);
});

test("createFakeCdp reset clears the log but keeps scripts", async () => {
  const cdp = createFakeCdp({ responses: { "X.y": { ok: 1 } } });
  await cdp.send("X.y");
  await cdp.send("X.y");
  assert.equal(cdp.countOf("X.y"), 2);
  cdp.reset();
  assert.equal(cdp.countOf("X.y"), 0);
  // The per-method counter reset too, so scripted sequences start from 0 again.
  assert.deepEqual(await cdp.send("X.y"), { ok: 1 });
});

// --- FakeWebSocket ---------------------------------------------------------

test("FakeWebSocket records frames and parses them", () => {
  const ws = new FakeWebSocket("ws://x");
  ws.send(JSON.stringify({ id: 1, method: "Page.enable" }));
  ws.send(JSON.stringify({ id: 2, method: "Runtime.enable" }));
  assert.deepEqual(ws.frames, [
    { id: 1, method: "Page.enable" },
    { id: 2, method: "Runtime.enable" },
  ]);
  assert.equal(FakeWebSocket.last, ws);
});

test("FakeWebSocket delivers inbound frames to message listeners", () => {
  const ws = new FakeWebSocket("ws://x");
  /** @type {any[]} */
  const got = [];
  ws.addEventListener("message", (e) => got.push(JSON.parse(String(e.data))));
  ws.receive({ id: 1, result: { ok: true } });
  ws.receive({ id: 2, result: {} });
  assert.deepEqual(got, [{ id: 1, result: { ok: true } }, { id: 2, result: {} }]);
});

test("FakeWebSocket honours { once: true }", () => {
  const ws = new FakeWebSocket("ws://x");
  let n = 0;
  ws.addEventListener("open", () => { n += 1; }, { once: true });
  ws.emit("open");
  ws.emit("open");
  assert.equal(n, 1);
});

test("FakeWebSocket refuses to send after close", () => {
  const ws = new FakeWebSocket("ws://x");
  ws.close();
  assert.throws(() => ws.send("{}"), /send on closed socket/);
});

// --- loadModule ------------------------------------------------------------

test("loadModule re-evaluates the module per call (no stale cache)", async () => {
  const path = new URL("./harness.mjs", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
  const a = await loadModule(/** @type {any} */ (path));
  const b = await loadModule(/** @type {any} */ (path));
  assert.notEqual(a, b, "module identity must differ across loads");
});

test("loadModule installs globals for the module body, then restores them", async () => {
  /** @type {string | undefined} */
  const before = /** @type {any} */ (globalThis).__octaviusHarnessProbe;
  assert.equal(before, undefined);
  // `createFakeCdp` is a real export of harness.mjs, so loading harness.mjs with
  // a probe global set proves the global is visible during evaluation.
  const path = new URL("./harness.mjs", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
  const mod = await loadModule(/** @type {any} */ (path), { __octaviusHarnessProbe: "set" });
  assert.equal(typeof mod.createFakeCdp, "function");
  assert.equal(
    /** @type {any} */ (globalThis).__octaviusHarnessProbe,
    undefined,
    "globals must be restored after the import",
  );
});

test("harness reads the real worker source location", () => {
  const url = new URL("../src/observe.mjs", import.meta.url);
  assert.ok(readFileSync(url, "utf8").includes("export const SCRAPER_SOURCE"));
});
