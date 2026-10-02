// Adapter-level `perceive()` tests (Phase 2, C12-C16).
//
// The orchestrator tests prove `perception/index.mjs` is wired correctly in
// isolation. These prove the two things only the *adapter* can provide, both of
// which were broken by construction before this file existed:
//
//   1. The ref registry survives between perceives. A registry created per call
//      hands out `e0, e1, ...` every time, which is the positional scheme D3
//      exists to replace — and it makes every diff a false whole-page change.
//   2. The previous model is cached per tab, so `diff` is non-null on the second
//      perceive. Without a cache there is no `prev`, so the model is never told
//      what changed.
//
// Both are adapter state, so neither is observable from the orchestrator's tests.

import { test } from "node:test";
import assert from "node:assert/strict";

import { createFakeCdp } from "./harness.mjs";

const ADAPTER_URL = new URL("../src/adapter.mjs", import.meta.url).href;

/**
 * A fake page: one tab, one AX tree, a box for every node.
 * @param {{buttons?: number, title?: string}} [options]
 */
function axNodes({ buttons = 2, title = "Results" } = {}) {
  /** @type {any[]} */
  const nodes = [
    {
      nodeId: "1",
      role: { value: "RootWebArea" },
      name: { value: title },
      backendDOMNodeId: 10,
      childIds: Array.from({ length: buttons }, (_, i) => String(100 + i)),
    },
  ];
  for (let i = 0; i < buttons; i += 1) {
    nodes.push({
      nodeId: String(100 + i),
      role: { value: "button" },
      name: { value: `Action ${i + 1}` },
      backendDOMNodeId: 200 + i,
      parentId: "1",
      childIds: [],
    });
  }
  return nodes;
}

/**
 * Boot an adapter over a fake CDP, with a mutable button count so a test can
 * simulate the page changing between two perceives.
 */
async function boot({ buttons = 2 } = {}) {
  const state = { buttons };

  const transport = createFakeCdp({
    responses: {
      "Target.getTargets": () => ({
        targetInfos: [{ targetId: "T1", type: "page", url: "https://example.com/", title: "Example" }],
      }),
      "Target.attachToTarget": () => ({ sessionId: "sess-T1" }),
      "Accessibility.getFullAXTree": () => ({ nodes: axNodes({ buttons: state.buttons }) }),
      "DOM.getDocument": () => ({ root: { nodeId: 1 } }),
      "DOM.querySelectorAll": () => ({ nodeIds: [1, 2, 3, 4] }),
      "DOM.describeNode": () => ({ node: { nodeName: "BUTTON", attributes: [] } }),
      "DOM.getBoxModel": () => ({
        model: { content: [0, 0, 0, 0, 80, 0, 80, 24, 0, 24, 0, 0], width: 80, height: 24 },
      }),
      "Runtime.evaluate": (/** @type {any} */ params) => {
        const expression = String(params?.expression ?? "");
        if (expression.includes("__octaviusUserInput === true")) return { result: { value: false } };
        if (expression.includes("querySelectorAll")) {
          return {
            result: {
              value: {
                url: "https://example.com/",
                origin: "https://example.com",
                title: "Example",
                readyState: "complete",
                text: "body",
                hasPasswordField: false,
                elements: [],
              },
            },
          };
        }
        if (expression.includes("document.readyState")) return { result: { value: "complete" } };
        return { result: { value: true } };
      },
    },
  });

  const mod = await import(ADAPTER_URL);
  const adapter = new mod.CdpBrowserAdapter();
  adapter.transport = /** @type {any} */ (transport);
  const targetsMod = await import(new URL("../src/cdp/targets.mjs", import.meta.url).href);
  adapter.targets = targetsMod.createTargetManager(/** @type {any} */ (transport));
  adapter.session = { sessionId: "s1", surfaceId: "f1" };
  adapter.transport.connected = () => true;

  const originalFetch = globalThis.fetch;
  globalThis.fetch = /** @type {any} */ (async () => ({
    json: async () => ({ webSocketDebuggerUrl: "ws://127.0.0.1:1/devtools/browser/x" }),
  }));
  await adapter.openSession({
    sessionId: "s1",
    surfaceId: "f1",
    profileId: "p",
    cdpUrl: "http://127.0.0.1:1",
    downloadPath: "D:/tmp",
  });
  globalThis.fetch = originalFetch;

  return { adapter, transport, state };
}

// --- the registry must outlive the call --------------------------------

test("a ref from one turn resolves in the next — the registry must outlive the call", async () => {
  // This is the test that actually pins the requirement.
  //
  // "Refs are identical across two perceives" is NOT sufficient: a registry
  // built per call deterministically hands out `e0, e1, e2` both times, so that
  // assertion passes against the broken implementation. Verified by mutation.
  //
  // What per-call registries actually break is *use*: a ref the model was given
  // in one turn must still resolve to a node on the next, because the model
  // acts on refs across turns. With a per-call registry `this.refs` is never
  // populated and every action would fail to resolve.
  const { adapter } = await boot({ buttons: 3 });
  const first = await adapter.perceive({ level: 2 });
  const ref = first.model.interactive[1].ref;
  assert.ok(ref, "the model was given no ref to act on");

  const resolved = adapter.resolveRef({ tabId: "t1", pageStateId: first.model.page.stateId, ref });
  assert.ok(resolved, "a ref handed to the model did not resolve on the next turn");
  assert.equal(typeof resolved.backendNodeId, "number");
});

test("a ref stops resolving after a page-state bump (D2)", async () => {
  const { adapter, transport } = await boot({ buttons: 2 });
  const first = await adapter.perceive({ level: 2 });
  const ref = first.model.interactive[0].ref;

  // A main-frame `Page.frameNavigated` has NO `parentId` field; the adapter
  // treats any `parentId !== undefined` as a sub-frame and correctly ignores it.
  transport.emit(
    "Page.frameNavigated",
    { frame: { id: "main", loaderId: "L2", url: "https://example.com/next" } },
    "sess-T1",
  );

  assert.equal(
    adapter.resolveRef({ tabId: "t1", pageStateId: first.model.page.stateId, ref }),
    null,
    "a ref from the previous page state still resolves, so a click would land on whatever replaced it",
  );
});

test("refs are identical across two perceives of an unchanged page", async () => {
  const { adapter } = await boot({ buttons: 3 });
  const first = await adapter.perceive({ level: 2 });
  const second = await adapter.perceive({ level: 2 });

  assert.deepEqual(
    first.model.interactive.map((/** @type {any} */ e) => e.ref),
    second.model.interactive.map((/** @type {any} */ e) => e.ref),
    "a per-call registry would reissue e0,e1,e2 and report a false full-page change",
  );
});

test("the second perceive of an unchanged page reports an empty diff", async () => {
  const { adapter } = await boot({ buttons: 3 });
  await adapter.perceive({ level: 2 });
  const second = await adapter.perceive({ level: 2 });

  assert.ok(second.model.diff, "the second perceive must have a previous model to diff against");
  assert.deepEqual(second.model.diff.added, [], "nothing was added");
  assert.deepEqual(second.model.diff.removed, [], "nothing was removed");
  assert.deepEqual(second.model.diff.changed, [], "nothing changed");
  assert.equal(second.model.diff.textChanged, false);
  // The load-bearing one. `next.page` used to be built without a `stateId`, so
  // this read as `true` for EVERY perceive — and an all-empty diff with
  // `navigation: true` passes every other assertion in this test, so without this
  // line the bug is invisible.
  assert.equal(second.model.diff.navigation, false, "an unchanged page was reported as a navigation");
  assert.equal(second.model.diff.pageTypeChanged, false);
});

test("a new element is reported as added, and only as added (the D3 storm)", async () => {
  const { adapter, state } = await boot({ buttons: 2 });
  await adapter.perceive({ level: 2 });

  // The page gains one button. The old engine re-indexed every element, so all
  // three looked new and all two looked gone: 3 added / 2 removed for one click.
  state.buttons = 3;
  const second = await adapter.perceive({ level: 2 });

  assert.equal(second.model.diff.added.length, 1, `storm: ${JSON.stringify(second.model.diff)}`);
  assert.equal(second.model.diff.removed.length, 0, `storm: ${JSON.stringify(second.model.diff)}`);
});

// --- the diff must be dropped across a navigation -----------------------

test("a navigation drops the cached model, so a new page is not a 200-added diff", async () => {
  const { adapter, transport } = await boot({ buttons: 2 });
  await adapter.perceive({ level: 2 });
  assert.ok(adapter.lastModelByTab.size > 0, "a model was cached");

  // The event the adapter actually listens to, on the actual session.
  transport.emit(
    "Page.frameNavigated",
    { frame: { id: "main", loaderId: "L2", url: "https://example.com/next" } },
    "sess-T1",
  );

  const after = await adapter.perceive({ level: 2 });
  assert.notEqual(after.model.page.stateId, "page-0", "the navigation did not bump the page state");
  assert.ok(after.model.diff, "a diff object is still produced");
  assert.deepEqual(after.model.diff.added, [], "a fresh page state reports no additions");
  assert.deepEqual(after.model.diff.removed, [], "and no removals — nothing was there before");
  assert.equal(after.model.diff.navigation, true, "but it is reported as a navigation");
});

test("a sub-frame navigation does NOT invalidate refs", async () => {
  // An ad iframe reloading must not kill every ref on the page. This is the
  // distinction that makes `parentId !== undefined` the filter.
  const { adapter, transport } = await boot({ buttons: 2 });
  const first = await adapter.perceive({ level: 2 });
  const ref = first.model.interactive[0].ref;

  transport.emit(
    "Page.frameNavigated",
    { frame: { id: "ad", parentId: "main", loaderId: "L3", url: "https://ads.example/" } },
    "sess-T1",
  );

  assert.equal(first.model.page.stateId, "page-0", "a sub-frame navigation bumped the page state");
  assert.ok(
    adapter.resolveRef({ tabId: "t1", pageStateId: "page-0", ref }),
    "an ad reload invalidated every ref on the page",
  );
});

// --- per-tab isolation ---------------------------------------------------

test("two tabs keep independent ref registries and independent diffs", async () => {
  const transport = createFakeCdp({
    responses: {
      "Target.getTargets": () => ({
        targetInfos: [
          { targetId: "T1", type: "page", url: "https://one.example/", title: "One" },
          { targetId: "T2", type: "page", url: "https://two.example/", title: "Two" },
        ],
      }),
      "Target.attachToTarget": (/** @type {any} */ params) => ({ sessionId: `sess-${String(params.targetId)}` }),
      "Accessibility.getFullAXTree": () => ({ nodes: axNodes({ buttons: 2 }) }),
      "DOM.getDocument": () => ({ root: { nodeId: 1 } }),
      "DOM.querySelectorAll": () => ({ nodeIds: [1, 2, 3] }),
      "DOM.describeNode": () => ({ node: { nodeName: "BUTTON", attributes: [] } }),
      "DOM.getBoxModel": () => ({
        model: { content: [0, 0, 0, 0, 80, 0, 80, 24, 0, 24, 0, 0], width: 80, height: 24 },
      }),
      "Runtime.evaluate": (/** @type {any} */ params) => {
        const expression = String(params?.expression ?? "");
        if (expression.includes("__octaviusUserInput === true")) return { result: { value: false } };
        if (expression.includes("querySelectorAll")) {
          return {
            result: {
              value: {
                url: "https://x.example/",
                origin: "https://x.example",
                title: "X",
                readyState: "complete",
                text: "",
                hasPasswordField: false,
                elements: [],
              },
            },
          };
        }
        if (expression.includes("document.readyState")) return { result: { value: "complete" } };
        return { result: { value: true } };
      },
    },
  });

  const mod = await import(ADAPTER_URL);
  const adapter = new mod.CdpBrowserAdapter();
  adapter.transport = /** @type {any} */ (transport);
  const targetsMod = await import(new URL("../src/cdp/targets.mjs", import.meta.url).href);
  adapter.targets = targetsMod.createTargetManager(/** @type {any} */ (transport));
  adapter.session = { sessionId: "s1", surfaceId: "f1" };
  adapter.transport.connected = () => true;

  const originalFetch = globalThis.fetch;
  globalThis.fetch = /** @type {any} */ (async () => ({
    json: async () => ({ webSocketDebuggerUrl: "ws://127.0.0.1:1/devtools/browser/x" }),
  }));
  await adapter.openSession({
    sessionId: "s1",
    surfaceId: "f1",
    profileId: "p",
    cdpUrl: "http://127.0.0.1:1",
    downloadPath: "D:/tmp",
  });
  globalThis.fetch = originalFetch;

  const t1a = await adapter.perceive({ tabId: "t1", level: 2 });
  const t2a = await adapter.perceive({ tabId: "t2", level: 2 });
  const t1b = await adapter.perceive({ tabId: "t1", level: 2 });

  // Same elements, same refs within a tab...
  assert.deepEqual(
    t1a.model.interactive.map((/** @type {any} */ e) => e.ref),
    t1b.model.interactive.map((/** @type {any} */ e) => e.ref),
  );
  // ...and t2's first perceive must NOT be diffed against t1's model.
  assert.equal(t2a.model.diff, null, "tab 2 inherited tab 1's previous model");
});

// --- request validation precedes the browser ----------------------------

test("an invalid level is refused without consulting the browser", async () => {
  const { adapter, transport } = await boot({ buttons: 1 });
  transport.reset();

  const result = await adapter.perceive({ level: 4 });
  assert.equal(result.model, null);
  assert.match(result.errors.join(" "), /level must be one of 0, 1, 2, 3/);
  assert.equal(transport.calls.length, 0, `a malformed request made CDP calls: ${transport.methods().join(", ")}`);
});

test("an invalid level is refused even with no session open", async () => {
  const mod = await import(ADAPTER_URL);
  const adapter = new mod.CdpBrowserAdapter();
  // No session, no tabs. The caller's mistake must still be named.
  const result = await adapter.perceive({ level: 99 });
  assert.match(result.errors.join(" "), /level must be one of/);
});
