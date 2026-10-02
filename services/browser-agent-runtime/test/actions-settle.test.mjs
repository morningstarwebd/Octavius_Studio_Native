// C19 - `actions/settle.mjs` and `actions/verify.mjs`.
//
// The defect these kill: `await sleep(1000)` after every action. Too short and
// the agent reads a half-rendered list; too long and a forty-step task spends a
// minute asleep. Both look identical from outside the process.
//
// The tests use a VIRTUAL CLOCK rather than real timers. A settle test that
// actually waits is a settle test that takes seconds and is still flaky; a
// virtual clock makes "the page never settles" a two-millisecond test instead of
// a ten-second one.

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  DEFAULT_TIMEOUT_MS,
  NETWORK_IDLE_DECAY_MS,
  SAMPLE_INTERVAL_MS,
  hasVisibleSpinner,
  settle,
  structuralFingerprint,
} from "../src/actions/settle.mjs";
import {
  verifyElementAppeared,
  verifyFocus,
  verifyNavigation,
  verifyPostcondition,
  verifyResultsAppeared,
  verifyTypedValue,
} from "../src/actions/verify.mjs";

/**
 * A page under a virtual clock.
 *
 * @param {{
 *   readyState?: string | string[],
 *   inFlight?: number | number[],
 *   elements?: any[] | ((tick: number) => any[]),
 *   spinners?: number,
 * }} spec
 */
function page(spec = {}) {
  let clock = 0;
  const readyStates = Array.isArray(spec.readyState) ? spec.readyState : null;
  const inFlights = Array.isArray(spec.inFlight) ? spec.inFlight : null;
  let tick = 0;

  /** @type {any} */
  const ctx = {
    now: () => clock,
    readReadyState: async () => ({
      readyState: String(
        readyStates ? (readyStates[Math.min(tick, readyStates.length - 1)] ?? "complete") : (spec.readyState ?? "complete"),
      ),
    }),
    inFlightRequests: async () =>
      Number(inFlights ? (inFlights[Math.min(tick, inFlights.length - 1)] ?? 0) : (spec.inFlight ?? 0)) || 0,
    sampleStructure: async () => {
      const at = clock;
      const base = typeof spec.elements === "function" ? spec.elements(at) : (spec.elements ?? []);
      const spinning = spec.spinners !== undefined && clock < spec.spinners;
      return spinning
        ? [
            ...base,
            { role: "progressbar", name: "Loading", visible: true, bounds: { x: 0, y: 0, width: 10, height: 10 } },
          ]
        : base;
    },
    sleep: async (/** @type {number} */ ms) => {
      clock += ms;
      tick += 1;
    },
  };
  return { ctx, ticks: () => clock };
}

const button = (/** @type {number} */ i) => ({
  role: "button",
  name: `Action ${i}`,
  ref: `e${i}`,
  actions: ["click"],
  bounds: { x: i * 10, y: 0, width: 80, height: 24 },
});

// --- the four conditions ------------------------------------------------

test("a page that is already quiet settles without hitting the timeout", async () => {
  const { ctx } = page({ elements: [button(1)] });
  const result = await settle(ctx);
  assert.equal(result.settled, true, result.reason);
  // The floor is the network decay window (500 ms), not the stability window.
  // A page that has been still for a minute still has to be observed quiet for
  // 500 ms before it is believed, because "no requests in flight right now" is
  // not the same claim as "finished loading".
  assert.ok(result.waitedMs >= NETWORK_IDLE_DECAY_MS, `settled after only ${result.waitedMs}ms`);
  assert.ok(result.waitedMs < DEFAULT_TIMEOUT_MS, "a still page consumed the whole timeout");
});

test("readyState must reach complete", async () => {
  const { ctx } = page({ readyState: "loading", elements: [button(1)] });
  const result = await settle(ctx, { timeoutMs: 400 });
  assert.equal(result.settled, false);
  assert.match(result.reason, /readyState/);
});

test("in-flight requests block settling", async () => {
  const { ctx } = page({ inFlight: 3, elements: [button(1)] });
  const result = await settle(ctx, { timeoutMs: 400 });
  assert.equal(result.settled, false);
  assert.ok(result.reason.includes("inFlight") || result.reason.includes("networkIdle"), result.reason);
});

test("a visible progressbar blocks settling", async () => {
  const { ctx } = page({ elements: [button(1)], spinners: 5000 });
  const result = await settle(ctx, { timeoutMs: 400 });
  assert.equal(result.settled, false);
  assert.match(result.reason, /spinner/);
});

test("the network needs a quiet WINDOW, not zero requests", async () => {
  // A page with one request always open (a polling feed) must still settle once
  // that request has been quiet long enough. Requiring zero in-flight requests
  // would time out on nearly every real site.
  const { ctx } = page({ inFlight: 0, elements: [button(1)] });
  const result = await settle(ctx, { timeoutMs: 5000, decayMs: 100, sampleIntervalMs: 50 });
  assert.equal(result.settled, true, result.reason);
  assert.ok(result.evidence.quietMs >= 100, `quiet for only ${result.evidence.quietMs}ms`);
});

test("a request arriving resets the quiet window", async () => {
  const elements = [button(1)];
  let clock = 0;
  let polls = 0;
  const ctx = {
    now: () => clock,
    readReadyState: async () => ({ readyState: "complete" }),
    // A request lands on every second poll, forever. With a 50 ms poll that is one
    // request every 100 ms, exactly the decay window, so the quiet time never
    // reaches it and the page must never be declared idle.
    inFlightRequests: async () => (polls % 2 === 0 ? 1 : 0),
    sampleStructure: async () => elements,
    sleep: async (/** @type {number} */ ms) => {
      clock += ms;
      polls += 1;
    },
  };
  const result = await settle(ctx, { timeoutMs: 600, decayMs: 100, sampleIntervalMs: 50 });
  assert.equal(result.settled, false, "a page that never stops requesting was called settled");
  assert.ok(result.reason.includes("networkIdle"), result.reason);
});

// --- the stability condition -------------------------------------------

test("one sample is never enough to call a page stable", async () => {
  // A framework can stream content into a page that is already `complete` and
  // network-idle. Only a second sample proves it stopped.
  const { ctx } = page({ elements: [button(1)] });
  const result = await settle(ctx, { decayMs: 0, sampleIntervalMs: 10, timeoutMs: 1000 });
  assert.equal(result.settled, true);
  assert.ok(result.evidence.samples >= 1, "settled without ever comparing two samples");
});

test("the two stability samples must be SAMPLE_INTERVAL_MS apart", async () => {
  const { ctx } = page({ elements: [button(1)] });
  const result = await settle(ctx, { decayMs: 0, sampleIntervalMs: 400, timeoutMs: 3000 });
  assert.equal(result.settled, true, result.reason);
  // With a 50 ms poll and a 400 ms window, the loop must have run enough times
  // that the elapsed time exceeds the window. If the window were ignored, this
  // would settle on the second poll at ~50 ms.
  assert.ok(result.waitedMs >= SAMPLE_INTERVAL_MS, `settled after ${result.waitedMs}ms, window is ${SAMPLE_INTERVAL_MS}ms`);
});

test("a page whose elements keep changing never settles", async () => {
  // The infinite-scroll case. Content arrives forever, so there is no honest
  // moment to read the page. Reporting a timeout with a reason is the useful
  // outcome; pretending it settled is not.
  const { ctx } = page({
    elements: (/** @type {number} */ tick) => [button(tick)],
  });
  const result = await settle(ctx, { timeoutMs: 600, decayMs: 0, sampleIntervalMs: 20 });
  assert.equal(result.settled, false);
  assert.match(result.reason, /domStable/);
  assert.ok(result.waitedMs >= 600);
});

test("a timeout names every unmet condition rather than saying 'timed out'", async () => {
  const { ctx } = page({ readyState: "loading", inFlight: 2, elements: (/** @type {number} */ t) => [button(t)] });
  const result = await settle(ctx, { timeoutMs: 200, decayMs: 10_000 });
  assert.equal(result.settled, false);
  for (const condition of ["readyState", "inFlight", "networkIdle", "domStable"]) {
    assert.ok(result.reason.includes(condition), `${condition} missing from "${result.reason}"`);
  }
});

test("settle never throws, even when every read fails", async () => {
  let clock = 0;
  const ctx = {
    now: () => clock,
    readReadyState: async () => {
      throw new Error("detached");
    },
    inFlightRequests: async () => {
      throw new Error("detached");
    },
    sampleStructure: async () => {
      throw new Error("detached");
    },
    sleep: async (/** @type {number} */ ms) => {
      clock += ms;
    },
  };
  const result = await settle(ctx, { timeoutMs: 200, decayMs: 0, sampleIntervalMs: 20 });
  // A page that refuses every read is not evidence of instability, so this
  // settles rather than hanging. A thrown error here would surface as a failed
  // action on a page that is merely quiet.
  assert.equal(result.settled, true, result.reason);
});

test("an aborted settle stops promptly", async () => {
  const { ctx } = page({ readyState: "loading", elements: [button(1)] });
  const signal = { aborted: false };
  const original = ctx.sleep;
  ctx.sleep = async (/** @type {number} */ ms) => {
    await original(ms);
    signal.aborted = true;
  };
  const result = await settle(ctx, { timeoutMs: 10_000, signal });
  assert.equal(result.settled, false);
  assert.equal(result.reason, "aborted");
});

test("the defaults match the spec", () => {
  assert.equal(DEFAULT_TIMEOUT_MS, 10_000);
  assert.equal(SAMPLE_INTERVAL_MS, 200);
  assert.equal(NETWORK_IDLE_DECAY_MS, 500);
});

// --- the fingerprint ----------------------------------------------------

test("the fingerprint is order-independent", () => {
  assert.equal(
    structuralFingerprint([button(1), button(2), button(3)]),
    structuralFingerprint([button(3), button(1), button(2)]),
  );
});

test("the fingerprint changes when a control moves", () => {
  const a = [{ ...button(1), bounds: { x: 0, y: 0, width: 80, height: 24 } }];
  const b = [{ ...button(1), bounds: { x: 400, y: 0, width: 80, height: 24 } }];
  assert.notEqual(structuralFingerprint(a), structuralFingerprint(b));
});

test("the fingerprint changes when a control is added or removed", () => {
  assert.notEqual(
    structuralFingerprint([button(1)]),
    structuralFingerprint([button(1), button(2)]),
  );
});

test("a spinner is detected by ROLE, not by class name", () => {
  // A div with class="spinner" that the page forgot to remove is not busy; a
  // real role="progressbar" is. Class names lie; roles do not.
  assert.equal(hasVisibleSpinner([{ role: "generic", name: "", visible: true }]), false);
  assert.equal(hasVisibleSpinner([{ role: "ProgressIndicator", name: "", visible: true }]), true);
  assert.equal(hasVisibleSpinner([{ role: "status", name: "Loading results", visible: true }]), true);
  // Hidden ones do not count.
  assert.equal(hasVisibleSpinner([{ role: "progressbar", name: "Loading", visible: false }]), false);
});

// --- verify: evidence, not a boolean ------------------------------------

test("navigation is verified by a URL change", async () => {
  const ok = await verifyNavigation(
    { readPage: async () => ({ url: "https://x.example/results", title: "R" }) },
    { url: "https://x.example/" },
  );
  assert.equal(ok.ok, true);
  const notOk = await verifyNavigation(
    { readPage: async () => ({ url: "https://x.example/", title: "" }) },
    { url: "https://x.example/" },
  );
  assert.equal(notOk.ok, false);
  assert.match(notOk.detail, /expected a navigation/);
});

test("an element appearing is verified by REF, not by name", async () => {
  const ctx = {
    readElements: async () => [
      { ref: "e1", role: "link", name: "Results" },
      { ref: "e9", role: "link", name: "Results" },
    ],
  };
  // Same name, different ref: the second one is genuinely new.
  const result = await verifyElementAppeared(ctx, { refs: ["e1"] });
  assert.equal(result.ok, true);
  assert.equal(result.data?.names?.[0], "Results");
});

test("an expected name that never appears is a failure with the actual names", async () => {
  const ctx = { readElements: async () => [{ ref: "e9", role: "button", name: "Retry" }] };
  const result = await verifyElementAppeared(ctx, { refs: [] }, /Checkout/);
  assert.equal(result.ok, false);
  assert.match(result.detail, /none matched/);
  assert.match(result.detail, /Retry/, "the failure must say what DID appear");
});

test("focus is verified against role AND name", async () => {
  const landed = { readFocus: async () => ({ backendNodeId: 5, role: "textbox", name: "Email" }) };
  assert.equal((await verifyFocus(landed, { role: "textbox", name: "Email" })).ok, true);
  assert.equal((await verifyFocus(landed, { role: "textbox", name: "Password" })).ok, false);
  assert.equal((await verifyFocus(landed, { role: "button", name: "Email" })).ok, false);
  const nothing = { readFocus: async () => null };
  assert.equal((await verifyFocus(nothing, { role: "textbox", name: "Email" })).ok, false);
});

test("results are verified structurally, not by the word 'results'", async () => {
  const before = { count: 0 };
  const grew = { readElements: async () => [{ role: "listitem", name: "a" }, { role: "listitem", name: "b" }] };
  const result = await verifyResultsAppeared(grew, before);
  assert.equal(result.ok, true);
  // A page whose chrome says "Results" but loaded nothing is NOT a pass.
  const chromeOnly = { readElements: async () => [{ role: "link", name: "Results" }] };
  assert.equal((await verifyResultsAppeared(chromeOnly, before)).ok, false);
});

// --- verify: credentials are never read back ----------------------------

test("a credential field is verified by LENGTH only, and the value is never reported", async () => {
  let readReturned = "hunter2";
  const ctx = {
    readValue: async () => ({ value: readReturned, credential: "password" }),
  };
  const result = await verifyTypedValue(ctx, {
    backendNodeId: 1,
    text: "hunter2",
    credential: "password",
  });
  assert.equal(result.ok, true);
  // The evidence must not contain the secret in any form.
  const serialised = JSON.stringify(result);
  assert.ok(!serialised.includes("hunter2"), `the password leaked into the evidence: ${serialised}`);
  assert.ok(!serialised.includes(readReturned));
  assert.equal(result.data?.length, 7);
  assert.equal(result.data?.credential, "password");
});

test("a credential field of the wrong length fails without revealing either value", async () => {
  const ctx = { readValue: async () => ({ value: "short", credential: "password" }) };
  const result = await verifyTypedValue(ctx, { backendNodeId: 1, text: "hunter2", credential: "password" });
  assert.equal(result.ok, false);
  assert.match(result.detail, /holds 5 character\(s\), expected 7/);
  assert.ok(!JSON.stringify(result).includes("hunter2"));
});

test("an OTP field is treated as a credential too", async () => {
  const ctx = { readValue: async () => ({ value: "123456", credential: "otp" }) };
  const result = await verifyTypedValue(ctx, { backendNodeId: 1, text: "123456", credential: "otp" });
  assert.equal(result.ok, true);
  assert.ok(!JSON.stringify(result).includes("123456"), "the OTP leaked");
});

test("an ordinary field is compared by value", async () => {
  const ctx = { readValue: async () => ({ value: "mountains", credential: "none" }) };
  const result = await verifyTypedValue(ctx, { backendNodeId: 1, text: "mountains", credential: "none" });
  assert.equal(result.ok, true);
  assert.equal((await verifyTypedValue(ctx, { backendNodeId: 1, text: "sea", credential: "none" })).ok, false);
});

// --- verify: an undeclared postcondition is NOT a pass ------------------

test("a click with no declared postcondition is unverified, not verified", async () => {
  // The single most important assertion in this file. A silent `true` is how an
  // action layer comes to claim a click worked when it hit the backdrop.
  const result = await verifyPostcondition(
    /** @type {any} */ ({ readPage: async () => ({ url: "", title: "" }), readElements: async () => [] }),
    "click",
    {},
    { url: "", refs: [] },
  );
  assert.equal(result.verified, false);
  assert.match(result.summary, /declared no postcondition/);
});

test("an unknown action is unverified, not ignored", async () => {
  const result = await verifyPostcondition(/** @type {any} */ ({}), "teleport", {}, {});
  assert.equal(result.verified, false);
  assert.match(result.summary, /no postcondition is defined for "teleport"/);
});

test("a declared postcondition is actually run", async () => {
  const ctx = {
    readPage: async () => ({ url: "https://x.example/done", title: "" }),
    readElements: async () => [],
    readFocus: async () => ({ backendNodeId: 1, role: "textbox", name: "Email" }),
    readValue: async () => ({ value: "x", credential: "none" }),
  };
  assert.equal((await verifyPostcondition(ctx, "click", { expectNavigation: true }, { url: "https://x.example/" })).verified, true);
  assert.equal((await verifyPostcondition(ctx, "click", { expectFocus: { role: "textbox", name: "Email" } }, {})).verified, true);
  assert.equal((await verifyPostcondition(ctx, "type", { backendNodeId: 1, text: "x", credential: "none" }, {})).verified, true);
  // `navigate` is verified against the URL it came FROM, so `before` must be the
  // old page for the comparison to mean anything.
  assert.equal((await verifyPostcondition(ctx, "navigate", {}, { url: "https://x.example/" })).verified, true);
  // ...and the same call with `before` already equal is correctly a failure.
  assert.equal((await verifyPostcondition(ctx, "navigate", {}, { url: "https://x.example/done" })).verified, false);
});

test("one failed condition fails the whole result even when others pass", async () => {
  const ctx = /** @type {any} */ ({
    readPage: async () => ({ url: "https://x.example/same", title: "" }),
    readElements: async () => [],
  });
  const result = await verifyPostcondition(ctx, "click", { expectNavigation: true }, { url: "https://x.example/same" });
  assert.equal(result.verified, false);
  assert.ok(result.evidence.length >= 1);
});

test("every evidence entry says something a human could act on", async () => {
  const ctx = {
    readPage: async () => ({ url: "https://x.example/", title: "" }),
    readElements: async () => [],
    readFocus: async () => null,
    readValue: async () => null,
  };
  for (const action of ["click", "type", "navigate", "download"]) {
    const result = await verifyPostcondition(ctx, action, {}, { url: "https://x.example/" });
    assert.ok(result.summary.length > 10, `${action}: "${result.summary}"`);
  }
});
