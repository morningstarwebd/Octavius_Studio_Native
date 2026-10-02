// Tab lifecycle tests for `cdp/targets.mjs`.
//
// The regression this file exists for is D1: `Target.attachToTarget` is absent
// repo-wide today, so `createTab` creates a target that is never attached and
// `switchTab` then reads the *wrong* page. Every test here drives the fake CDP
// directly — no Chromium, no adapter.

import { test } from "node:test";
import assert from "node:assert/strict";

import { createFakeCdp } from "./harness.mjs";

const TARGETS_URL = new URL("../src/cdp/targets.mjs", import.meta.url).href;

/**
 * Build a target manager over a fake transport.
 *
 * The fake answers `Target.*` calls from a small script and lets a test drive
 * browser events (`Target.attachedToTarget`, `Inspector.targetCrashed`, …) by
 * hand, because those arrive asynchronously and are the interesting part.
 *
 * @param {Record<string, any | ((params: any, sessionId?: string) => any)>} [responses]
 */
async function manager(responses = {}) {
  const transport = createFakeCdp({
    responses: {
      "Target.attachToTarget": (/** @type {any} */ params) => ({
        sessionId: `sess-${String(params?.targetId)}`,
      }),
      "Target.getTargets": () => ({ targetInfos: [] }),
      ...responses,
    },
  });
  const mod = await import(TARGETS_URL);
  const targets = mod.createTargetManager(/** @type {any} */ (transport));
  return { targets, transport };
}

// --- start -----------------------------------------------------------------

test("start enables discovery and flattened auto-attach, then reconciles", async () => {
  const { targets, transport } = await manager();
  await targets.start();
  const methods = transport.methods();
  assert.ok(methods.includes("Target.setDiscoverTargets"));
  assert.ok(methods.includes("Target.setAutoAttach"));
  // Reconciliation is what adopts a page that was already open before autoAttach
  // landed — otherwise that tab would never get a session.
  assert.ok(methods.includes("Target.getTargets"));

  const autoAttach = transport.callsFor("Target.setAutoAttach")[0].params;
  assert.equal(autoAttach.autoAttach, true);
  assert.equal(autoAttach.waitForDebuggerOnStart, false);
  // `flatten: true` is what makes one browser socket multiplex per-target
  // sessions. Without it the single-socket design does not work at all.
  assert.equal(autoAttach.flatten, true);
});

test("attachAll adopts every page target that already exists", async () => {
  const { targets, transport } = await manager({
    "Target.getTargets": () => ({
      targetInfos: [
        { targetId: "T1", type: "page", url: "https://a/", title: "A" },
        { targetId: "T2", type: "page", url: "https://b/", title: "B" },
        { targetId: "W1", type: "worker", url: "", title: "" },
        { targetId: "I1", type: "iframe", url: "", title: "" },
      ],
    }),
  });
  const attached = await targets.attachAll();
  // Only page targets become tabs. A worker or an iframe appearing in the tab
  // strip would be a product bug.
  assert.deepEqual(attached.map((/** @type {any} */ a) => a.targetId).sort(), ["T1", "T2"]);
  assert.equal(targets.tab("T1")?.url, "https://a/");
  assert.equal(targets.tab("T1")?.title, "A");
  assert.equal(targets.tab("W1"), undefined);
  assert.equal(targets.tab("I1"), undefined);
});

test("attach memoises the session per target", async () => {
  const { targets, transport } = await manager();
  const first = await targets.attach("T1");
  const second = await targets.attach("T1");
  assert.equal(first, "sess-T1");
  assert.equal(second, first, "a second attach must reuse the session");
  assert.equal(transport.countOf("Target.attachToTarget"), 1);
  assert.equal(targets.sessionFor("T1"), "sess-T1");
  assert.equal(targets.targetFor("sess-T1"), "T1");
});

test("an unattached target has no session", async () => {
  const { targets } = await manager();
  assert.equal(targets.sessionFor("nope"), "");
  assert.equal(targets.targetFor("sess-nope"), "");
  assert.equal(targets.isAlive("nope"), false);
});

// --- lifecycle events ------------------------------------------------------

test("attachedToTarget adopts a newly created page with its auto session", async () => {
  const { targets, transport } = await manager();
  transport.emit(
    "Target.attachedToTarget",
    { targetId: "T9", targetInfo: { type: "page", url: "https://new/", title: "New" } },
    "sess-auto",
  );
  const state = targets.tab("T9");
  assert.equal(state?.attached, true);
  assert.equal(state?.sessionId, "sess-auto");
  // Auto-attach already attached it, so we must NOT issue a second
  // `attachToTarget` for it.
  assert.equal(transport.countOf("Target.attachToTarget"), 0);
  assert.equal(targets.isAlive("T9"), true);
});

test("attachedToTarget ignores a non-page target", async () => {
  const { targets, transport } = await manager();
  transport.emit(
    "Target.attachedToTarget",
    { targetId: "W9", targetInfo: { type: "service_worker" } },
    "sess-w",
  );
  assert.equal(targets.tab("W9"), undefined, "a service worker must not become a tab");
});

test("targetCreated without an attach event is tracked as unattached", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.targetCreated", {
    targetInfo: { targetId: "T7", type: "page", url: "https://c/", title: "C" },
  });
  const state = targets.tab("T7");
  assert.equal(state?.attached, false, "a targetCreated alone is not attached");
  assert.equal(state?.url, "https://c/");
  assert.equal(targets.isAlive("T7"), false, "unattached is not alive");
});

test("targetCreated for a non-page target is ignored", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.targetCreated", { targetInfo: { targetId: "W7", type: "worker" } });
  assert.equal(targets.tab("W7"), undefined);
});

test("targetCreated does not clobber a target already adopted by attachedToTarget", async () => {
  // Both events can fire for one target. Whichever arrives second must not reset
  // an attached tab back to unattached, which would strand it.
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page" } }, "s1");
  transport.emit("Target.targetCreated", { targetInfo: { targetId: "T1", type: "page", url: "https://a/" } });
  assert.equal(targets.tab("T1")?.attached, true);
  assert.equal(targets.sessionFor("T1"), "s1");
});

test("targetInfoChanged updates the url and title", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page", url: "https://a/", title: "A" } }, "s1");
  transport.emit("Target.targetInfoChanged", { targetInfo: { targetId: "T1", url: "https://a2/", title: "A2" } });
  assert.equal(targets.tab("T1")?.url, "https://a2/");
  assert.equal(targets.tab("T1")?.title, "A2");
});

test("targetDestroyed removes the tab and forgets its session", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page" } }, "s1");
  assert.equal(targets.targetFor("s1"), "T1");
  transport.emit("Target.targetDestroyed", { targetId: "T1" });
  assert.equal(targets.tab("T1"), undefined);
  assert.equal(targets.targetFor("s1"), "", "a dead session must not still resolve");
});

test("detachedFromTarget marks the tab DEAD, not merely unattached", async () => {
  // This is the D1 safety property: if a detach left the tab "alive", the next
  // command would be routed to a session that no longer exists and the adapter
  // would read whatever page that id happens to resolve to.
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page" } }, "s1");
  transport.emit("Target.detachedFromTarget", { targetId: "T1" }, "s1");
  const state = targets.tab("T1");
  assert.equal(state?.attached, false);
  assert.equal(state?.alive, false);
  assert.equal(state?.sessionId, undefined);
  assert.equal(targets.isAlive("T1"), false);
});

test("a crash marks the tab dead and fires the crashed event", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page" } }, "s1");
  /** @type {string[]} */
  const crashed = [];
  targets.on("crashed", (/** @type {any} */ payload) => crashed.push(payload?.targetId));
  transport.emit("Inspector.targetCrashed", {}, "s1");
  assert.deepEqual(crashed, ["T1"]);
  assert.equal(targets.isAlive("T1"), false);
  // A crashed tab must not be silently re-attempted; the adapter surfaces
  // TAB_CRASHED from this state.
  assert.equal(targets.tab("T1")?.alive, false);
});

test("a crash for an unknown session is ignored", async () => {
  const { targets, transport } = await manager();
  /** @type {any[]} */
  const crashed = [];
  targets.on("crashed", (/** @type {any} */ payload) => crashed.push(payload));
  transport.emit("Inspector.targetCrashed", {}, "sess-unknown");
  assert.deepEqual(crashed, []);
});

// --- explicit operations ---------------------------------------------------

test("createTarget attaches immediately", async () => {
  // Today's `createTab` creates a target that is never attached, so every
  // subsequent call still talks to tab 1.
  const { targets, transport } = await manager({
    "Target.createTarget": () => ({ targetId: "TNEW" }),
  });
  const targetId = await targets.createTarget("https://example.com/");
  assert.equal(targetId, "TNEW");
  assert.equal(targets.sessionFor("TNEW"), "sess-TNEW");
  assert.equal(targets.isAlive("TNEW"), true);
  const created = transport.callsFor("Target.createTarget")[0];
  assert.equal(created.params.url, "https://example.com/");
  // create then attach, in that order.
  const order = transport.calls.filter((c) => c.method.startsWith("Target."));
  assert.ok(
    order.findIndex((c) => c.method === "Target.createTarget") <
      order.findIndex((c) => c.method === "Target.attachToTarget"),
  );
});

test("closeTarget detaches, closes and forgets the tab", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page" } }, "s1");
  await targets.closeTarget("T1");
  assert.ok(transport.callsFor("Target.closeTarget").length === 1);
  assert.equal(targets.tab("T1"), undefined);
  assert.equal(targets.targetFor("s1"), "");
});

test("closeTarget on an unknown target is a no-op, not a throw", async () => {
  const { targets } = await manager();
  await assert.doesNotReject(() => targets.closeTarget("nope"));
});

test("activateTarget forwards the call", async () => {
  const { targets, transport } = await manager();
  await targets.activateTarget("T1");
  assert.equal(transport.callsFor("Target.activateTarget")[0].params.targetId, "T1");
});

test("detach clears the session and fires detached", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page" } }, "s1");
  /** @type {string[]} */
  const detached = [];
  targets.on("detached", (/** @type {any} */ payload) => detached.push(payload?.targetId));
  await targets.detach("T1");
  assert.deepEqual(detached, ["T1"]);
  assert.equal(targets.tab("T1")?.attached, false);
  assert.ok(transport.callsFor("Target.detachFromTarget").length === 1);
});

test("detach on a never-attached target does not call the browser", async () => {
  const { targets, transport } = await manager();
  await targets.detach("nope");
  assert.equal(transport.countOf("Target.detachFromTarget"), 0);
});

test("listTabs returns every known page target", async () => {
  const { targets, transport } = await manager();
  transport.emit("Target.attachedToTarget", { targetId: "T1", targetInfo: { type: "page" } }, "s1");
  transport.emit("Target.attachedToTarget", { targetId: "T2", targetInfo: { type: "page" } }, "s2");
  assert.deepEqual(targets.listTabs().map((/** @type {any} */ t) => t.targetId).sort(), ["T1", "T2"]);
});
