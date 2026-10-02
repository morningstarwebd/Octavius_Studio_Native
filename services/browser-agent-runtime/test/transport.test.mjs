// Transport tests: sessionId routing, timeouts, and diagnostics redaction.
//
// These are the three properties `cdp/transport.mjs` adds over the deleted
// `cdp.mjs`. Everything else is behaviour that must not change, and the
// characterisation of that lives in `observe.test.mjs` / `protocol.test.mjs`.

import { test } from "node:test";
import assert from "node:assert/strict";
import { FakeWebSocket } from "./harness.mjs";

/**
 * Build a connected transport over a `FakeWebSocket`.
 *
 * The socket constructor is **injected** rather than installed on `globalThis`:
 * `loadModule` restores globals in a `finally`, so a global would already be
 * gone by the time `connect()` runs. Injection is also better design.
 *
 * `auto` makes the fake echo each outbound frame back as a `message` event so a
 * responder can answer it, which is how a real browser behaves. It is **opt-in**:
 * tests that drive `ws.receive(...)` by hand, and tests that assert a timeout,
 * must not also get an automatic answer.
 *
 * @param {object} [options]
 * @param {Record<string, any | ((params: any, sessionId?: string) => any)>} [options.responses]
 * @param {any} [options.transportOptions] passed through to `createTransport`
 * @param {boolean} [options.auto]
 */
async function connected({ responses = {}, transportOptions = {}, auto = false } = {}) {
  /** @type {FakeWebSocket | null} */
  let ws = null;
  class RecordingSocket extends FakeWebSocket {
    /** @param {string} url */
    constructor(url) {
      super(url);
      ws = this;
      /**
       * Set by the auto-responder. Deliberately NOT a `message` event: a real
       * WebSocket never delivers an outbound frame back to the sender, and
       * echoing one into the same channel would make the transport settle its
       * own pending call with its own request.
       * @type {((raw: string) => void) | null}
       */
      this.onSend = null;
    }
    /** @param {string} raw */
    send(raw) {
      super.send(raw);
      if (auto) this.onSend?.(raw);
    }
  }
  const mod = await import(new URL("../src/cdp/transport.mjs", import.meta.url).href);
  // A short default keeps an unanswered call fast to fail; the tests that care
  // about the real 15s default assert the exported constant instead.
  const transport = mod.createTransport({
    defaultTimeoutMs: 400,
    ...transportOptions,
    webSocketImpl: RecordingSocket,
  });
  const opened = transport.connect("ws://browser/devtools/browser/abc");
  await Promise.resolve();
  /** @type {any} */ (ws).emit("open");
  await opened;
  if (!ws) throw new Error("FakeWebSocket was never constructed");

  if (auto) {
    /** @type {any} */ (ws).onSend = (/** @type {string} */ raw) => {
      const frame = JSON.parse(String(raw));
      // Only answer REQUESTS. A frame without a `method` is a response, and
      // replying to one would make this responder answer its own reply forever.
      if (typeof frame.id !== "number" || typeof frame.method !== "string") return;
      const scripted = responses[frame.method];
      if (scripted instanceof Error) {
        /** @type {any} */ (ws).receive({ id: frame.id, error: { message: scripted.message } });
        return;
      }
      const result = typeof scripted === "function" ? scripted(frame.params, frame.sessionId) ?? {} : scripted ?? {};
      /** @type {any} */ (ws).receive({ id: frame.id, result, sessionId: frame.sessionId });
    };
  }

  return { transport, ws: /** @type {any} */ (ws), mod };
}

// --- connection ------------------------------------------------------------

test("connect takes a browser-level url and reaches the open state", async () => {
  const { transport, ws } = await connected();
  assert.match(String(ws.url), /^ws:\/\/browser\/devtools\/browser\//);
  assert.equal(transport.connected(), true);
});

test("send before connect rejects with BROWSER_NOT_READY", async () => {
  const mod = await import(new URL("../src/cdp/transport.mjs", import.meta.url).href);
  await assert.rejects(() => mod.createTransport().send("X"), /BROWSER_NOT_READY/);
});

// --- sessionId: the parameter that had zero callers (D1) ---------------------

test("send writes the sessionId onto the frame (the dead param, finally used)", async () => {
  const { transport, ws } = await connected({ auto: true });
  await transport.send("Accessibility.getFullAXTree", {}, "SESSION-A");
  await transport.send("Accessibility.getFullAXTree", {}, "SESSION-B");
  await transport.send("Target.setAutoAttach");
  assert.deepEqual(
    ws.frames.map((/** @type {any} */ f) => f.sessionId),
    ["SESSION-A", "SESSION-B", undefined],
  );
});

test("responses are correlated by id, not by arrival order", async () => {
  const { transport, ws } = await connected();
  const first = transport.send("Runtime.evaluate", { expression: "one" }, "S1");
  const second = transport.send("Runtime.evaluate", { expression: "two" }, "S1");
  const [f1, f2] = ws.frames;
  // Answer out of order on purpose.
  ws.receive({ id: f2.id, result: { value: "two" } });
  ws.receive({ id: f1.id, result: { value: "one" } });
  assert.equal((await first).value, "one");
  assert.equal((await second).value, "two");
});

test("a scripted response function receives the frame's sessionId", async () => {
  const { transport } = await connected({
    auto: true,
    responses: {
        "DOM.getBoxModel": (
          /** @type {any} */ _p,
          /** @type {string | undefined} */ sessionId,
        ) => ({ session: sessionId }),
      },
  });
  const result = await transport.send("DOM.getBoxModel", { backendNodeId: 1 }, "S9");
  assert.equal(result.session, "S9");
});

// --- event routing by sessionId --------------------------------------------

test("events are routed by method AND carry their sessionId", async () => {
  const { transport, ws } = await connected();
  /** @type {string[]} */
  const seen = [];
  transport.on("Page.frameNavigated", (/** @type {any} */ params, /** @type {string | undefined} */ sessionId) => {
    seen.push(`${String(params?.frame?.url)}@${sessionId}`);
  });
  transport.on(
    "Inspector.targetCrashed",
    (/** @type {any} */ _params, /** @type {string | undefined} */ sessionId) =>
      seen.push(`crash@${sessionId}`),
  );
  transport.on("Page.domContentEventFired", () => seen.push("other"));
  ws.receive({ method: "Page.frameNavigated", params: { frame: { url: "https://a/" } }, sessionId: "S1" });
  ws.receive({ method: "Page.frameNavigated", params: { frame: { url: "https://b/" } }, sessionId: "S2" });
  ws.receive({ method: "Inspector.targetCrashed", params: {}, sessionId: "S2" });
  assert.deepEqual(seen, ["https://a/@S1", "https://b/@S2", "crash@S2"]);
});

test("a wildcard handler receives every event", async () => {
  const { transport, ws } = await connected();
  /** @type {string[]} */
  const all = [];
  transport.on(
    "*",
    (/** @type {any} */ _params, /** @type {string | undefined} */ sessionId) =>
      all.push(String(sessionId)),
  );
  ws.receive({ method: "Page.loadEventFired", params: {}, sessionId: "S1" });
  ws.receive({ method: "Target.targetCreated", params: {}, sessionId: undefined });
  assert.deepEqual(all, ["S1", "undefined"]);
});

test("an event with no registered handler is ignored, not thrown", async () => {
  const { ws } = await connected();
  assert.doesNotThrow(() => {
    ws.receive({ method: "Nothing.listening", params: {} });
    ws.receive({ id: 9999, result: {} });
  });
});

// --- timeouts (D9) ---------------------------------------------------------

test("a per-call timeout rejects and forgets the pending entry (D9)", async () => {
  const { transport } = await connected(); // nothing answers
  await assert.rejects(
    () => transport.send("Accessibility.getFullAXTree", {}, "S1", { timeoutMs: 25 }),
    /ACTION_TIMEOUT/,
  );
});

test("a per-method timeout override is honoured", async () => {
  const { transport } = await connected({ transportOptions: { methodTimeouts: { "Page.navigate": 20 } } });
  await assert.rejects(() => transport.send("Page.navigate", { url: "https://x/" }), /ACTION_TIMEOUT/);
});

test("a per-call timeout beats a longer per-method default", async () => {
  const { transport } = await connected({ transportOptions: { methodTimeouts: { "Page.navigate": 5000 } } });
  await assert.rejects(
    () => transport.send("Page.navigate", { url: "https://x/" }, undefined, { timeoutMs: 20 }),
    /ACTION_TIMEOUT/,
  );
});

test("the default timeout is 15s", async () => {
  const mod = await import(new URL("../src/cdp/transport.mjs", import.meta.url).href);
  assert.equal(mod.DEFAULT_TIMEOUT_MS, 15000);
});

test("a timed-out call does not later resolve from a stale frame", async () => {
  const { transport, ws } = await connected();
  await assert.rejects(
    () => transport.send("Accessibility.getFullAXTree", {}, "S1", { timeoutMs: 20 }),
    /ACTION_TIMEOUT/,
  );
  const id = ws.frames[0].id;
  assert.doesNotThrow(() => ws.receive({ id, result: { late: true } }));
});

test("a CDP error response rejects with the method named (D9 diagnosable)", async () => {
  const { transport } = await connected({
    auto: true,
    responses: { "DOM.getBoxModel": new Error("No node with given id found") },
  });
  await assert.rejects(
    () => transport.send("DOM.getBoxModel", { backendNodeId: 9 }, "S1"),
    /DOM\.getBoxModel: No node with given id found/,
  );
});

test("close rejects every in-flight call and clears the socket", async () => {
  const { transport } = await connected();
  const inflight = transport.send("Accessibility.getFullAXTree", {}, "S1");
  transport.close(1000, "done");
  await assert.rejects(inflight, /BROWSER_SESSION_CLOSED/);
  assert.equal(transport.connected(), false);
});

// --- diagnostics (D8 / §153) ------------------------------------------------

test("diagnostics records both directions with a monotonic counter", async () => {
  // No auto-responder: every frame is driven by hand so the recorded sequence is
  // exactly what this test asserts, with nothing injected by the harness.
  const { transport, ws } = await connected();
  const inflight = transport.send("Runtime.evaluate", { expression: "1" }, "S1");
  assert.deepEqual(
    transport.diagnostics().map((/** @type {any} */ entry) => entry.direction),
    ["out"],
  );
  ws.receive({ id: ws.frames[0].id, result: { value: 1 } });
  await inflight;
  ws.receive({ method: "Page.loadEventFired", params: {}, sessionId: "S1" });
  const log = transport.diagnostics();
  assert.deepEqual(
    log.map((/** @type {any} */ entry) => entry.direction),
    ["out", "in", "in"],
  );
  assert.deepEqual(
    log.map((/** @type {any} */ entry) => entry.at),
    [0, 1, 2],
  );
  assert.equal(log[0].frame.method, "Runtime.evaluate");
  assert.equal(log[2].frame.method, "Page.loadEventFired");
  assert.equal(log[2].frame.sessionId, "S1");
});

test("diagnostics redacts a typed value but keeps the frame usable", async () => {
  const { transport } = await connected({ auto: true });
  // Not awaited: the outbound frame is recorded synchronously, and `Input.insertText`
  // has no scripted response.
  void transport.send("Input.insertText", { text: "hunter2", backendNodeId: 3 }, "S1");
  const frame = transport.diagnostics()[0].frame;
  assert.equal(frame.params?.backendNodeId, 3);
  assert.equal(frame.params?.text, "[redacted]");
  assert.ok(!JSON.stringify(transport.diagnostics()).includes("hunter2"));
});

test("diagnostics redacts a value returned inside a result", async () => {
  const { transport } = await connected({
    auto: true,
    responses: {
      "Runtime.evaluate": () => ({ result: { value: "the-secret", description: "kept" } }),
    },
  });
  await transport.send("Runtime.evaluate", { expression: "x" }, "S1");
  const serialised = JSON.stringify(transport.diagnostics());
  assert.ok(!serialised.includes("the-secret"), "a returned value leaked");
  assert.ok(serialised.includes("kept"), "a harmless field was over-redacted");
});

test("diagnostics redacts every credential-shaped key", async () => {
  const { transport } = await connected({ auto: true });
  void transport.send("Network.setCookie", {
    name: "session",
    value: "abc123",
    password: "p",
    token: "t",
    cookie: "c",
    otp: "123456",
    cvv: "999",
    url: "https://example.com",
  });
  const frame = transport.diagnostics()[0].frame;
  for (const key of ["value", "password", "token", "cookie", "otp", "cvv"]) {
    assert.equal(frame.params?.[key], "[redacted]", `${key} was not redacted`);
  }
  assert.equal(frame.params?.url, "https://example.com", "a non-secret was redacted");
});

test("diagnostics is a bounded ring buffer", async () => {
  const { transport, ws } = await connected({ transportOptions: { diagnosticsLimit: 5 } });
  for (let i = 0; i < 20; i += 1) {
    ws.receive({ method: "Page.frameNavigated", params: { frame: { url: `https://${i}/` } } });
  }
  const log = transport.diagnostics();
  assert.equal(log.length, 5);
  assert.equal(log[0].frame.params?.frame?.url, "https://15/");
  assert.equal(log[4].frame.params?.frame?.url, "https://19/");
});

test("diagnostics returns a copy, so a caller cannot corrupt the buffer", async () => {
  const { transport, ws } = await connected();
  ws.receive({ method: "Page.loadEventFired", params: {} });
  const log = transport.diagnostics();
  log.push({ at: 999, direction: "fake", frame: {} });
  assert.equal(transport.diagnostics().length, 1);
});

test("a truncated inbound frame does not throw and does not settle the call", async () => {
  const { transport, ws } = await connected();
  const inflight = transport.send("Accessibility.getFullAXTree", {}, "S1", { timeoutMs: 25 });
  assert.doesNotThrow(() => ws.receive("not json at all"));
  await assert.rejects(inflight, /ACTION_TIMEOUT/);
});
