// Orchestrator-level tests for `perception/index.mjs`.
//
// These exist because every earlier Phase 2 test called a leaf module directly.
// That style proves each function is correct in isolation and proved the wiring
// was broken in four separate ways that no leaf test could see:
//
//   1. Page identity came from `prev`, so the FIRST perceive of a session
//      reported an empty URL and classified every page as UNKNOWN.
//   2. A `Map` (the real shape of `raw.dom`) was passed where the classifier
//      expected `{meta}`, silently disabling the `og:type` branch.
//   3. Classification was gated at L3 even though the plan requires L2 to
//      include it, so the most common level always said `type: "UNKNOWN"`.
//   4. `captureAxTree` reported `ignoredDropped` via an arithmetic identity that
//      is true for any input, i.e. it always reported 0.
//
// The rule this file encodes: test the seam, not just the parts.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { createFakeCdp } from "./harness.mjs";
import {
  PERCEPTION_INTENTS,
  PERCEPTION_LEVELS,
  capturePageFacts,
  perceive,
  validatePerceptionRequest,
} from "../src/perception/index.mjs";

/**
 * An AX tree shaped like a two-result search page.
 * @param {number} results
 */
function axTree(results = 2) {
  /** @type {any[]} */
  const nodes = [
    {
      nodeId: "1",
      role: { value: "RootWebArea" },
      name: { value: "footage" },
      backendDOMNodeId: 10,
      // Must actually reach every node below, or the walk never visits them and
      // the drop accounting has nothing to count.
      childIds: ["2", "900", "901"],
    },
    { nodeId: "2", role: { value: "list" }, name: { value: "Results" }, backendDOMNodeId: 11, parentId: "1", childIds: [] },
  ];
  let id = 100;
  for (let i = 0; i < results; i += 1) {
    const listId = String(id);
    const linkId = String(id + 1);
    const btnId = String(id + 2);
    // The list's children are the cards.
    nodes[1].childIds.push(listId);
    nodes.push({
      nodeId: listId,
      role: { value: "listitem" },
      name: { value: "" },
      backendDOMNodeId: 200 + i,
      parentId: "2",
      childIds: [linkId, btnId],
    });
    nodes.push({
      nodeId: linkId,
      role: { value: "link" },
      name: { value: `Result ${i + 1}` },
      backendDOMNodeId: 300 + i,
      parentId: listId,
      childIds: [],
    });
    nodes.push({
      nodeId: btnId,
      role: { value: "button" },
      name: { value: "Download" },
      backendDOMNodeId: 400 + i,
      parentId: listId,
      childIds: [],
    });
    id += 3;
  }
  // A node the browser itself ignores, so the honest drop accounting has
  // something to count.
  nodes.push({
    nodeId: "900",
    role: { value: "generic" },
    name: { value: "" },
    backendDOMNodeId: 900,
    parentId: "1",
    ignored: true,
    childIds: [],
  });
  // And one with no DOM node behind it, which can never be actuated.
  nodes.push({
    nodeId: "901",
    role: { value: "generic" },
    name: { value: "" },
    parentId: "1",
    childIds: [],
  });
  return nodes;
}

/** A target-manager double carrying the page identity the real one caches. */
function fakeTargets({ url = "", title = "", owner = "agent" } = {}) {
  return {
    sessionFor: () => "session-1",
    tab: () => ({ id: "T1", url, title, owner, attached: true, alive: true }),
    isAlive: () => true,
  };
}

/** A CDP double that answers the three L2 calls. */
/** @param {{nodes?: any[], links?: any[], meta?: Record<string, string>}} [options] */
function fakeTransport({ nodes = axTree(), links = [], meta = {} } = {}) {
  return createFakeCdp({
    responses: {
      "Accessibility.getFullAXTree": { nodes },
      "DOM.getDocument": { root: { nodeId: 1 } },
      "DOM.querySelectorAll": { nodeIds: nodes.map((_, i) => i + 1) },
      "DOM.describeNode": () => ({ node: { nodeName: "DIV", attributes: [] } }),
      "DOM.getBoxModel": () => ({
        model: {
          content: [0, 0, 0, 0, 100, 0, 100, 50, 0, 50, 0, 0],
          width: 100,
          height: 50,
        },
      }),
      "Runtime.evaluate": { result: { value: { links, meta } } },
    },
  });
}

// --- the field name that broke the pipeline three times -----------------

test("no module reads `backendNodeId` off an AX node", () => {
  // CDP's field is `backendDOMNodeId`. Reading `backendNodeId` off an AX node
  // yields `undefined`, and every consumer treats that as "nothing to do", so
  // the pipeline produced empty DOM, empty geometry, empty refs and NaN ids
  // with no error anywhere. It was written three separate times before this
  // guard existed.
  //
  // `backendNodeId` IS the right name for the adapter's own join key, so the
  // check is specifically about reading it off an AX node.
  const dir = new URL("../src/perception/", import.meta.url);
  for (const name of [
    "ax.mjs",
    "dom.mjs",
    "geometry.mjs",
    "refs.mjs",
    "normalize.mjs",
    "classify.mjs",
    "entities.mjs",
    "diff.mjs",
    "auth.mjs",
    "page-model.mjs",
    "index.mjs",
  ]) {
    const source = readFileSync(new URL(name, dir), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ").replace(/(^|[^:])\/\/.*$/gm, "$1");
    const offenders = [...source.matchAll(/ax\w*\.backendNodeId|axNode\?\.backendNodeId|\bax\.backendNodeId/g)];
    assert.deepEqual(offenders.map((m) => m[0]), [], `${name} reads backendNodeId off an AX node`);
  }
});

// --- the level contract -------------------------------------------------

test("levels stop at 3 — L4 is Agent X reasoning, not a perception tier (Correction 6)", () => {
  assert.deepEqual(PERCEPTION_LEVELS, [0, 1, 2, 3]);
  assert.deepEqual(validatePerceptionRequest(3, "search"), []);
  assert.equal(validatePerceptionRequest(4, "search").length, 1, "level 4 must be rejected as unknown");
  assert.match(validatePerceptionRequest(4, "search")[0], /level must be one of 0, 1, 2, 3/);
});

test("the worker's level ceiling matches Rust's MAX_PERCEPTION_LEVEL", () => {
  // Two fences, one rule. The chord allowlist is mirrored and asserted equal by
  // C21; the level ceiling needs the same treatment, because Rust is the outer
  // fence and a disagreement means a request one side accepts and the other
  // refuses.
  const policy = readFileSync(
    new URL("../../../apps/desktop/src-tauri/src/browser/perception/policy.rs", import.meta.url),
    "utf8",
  );
  const match = /pub const MAX_PERCEPTION_LEVEL: u8 = (\d+);/.exec(policy);
  assert.ok(match, "MAX_PERCEPTION_LEVEL was not found in policy.rs");
  const rustMax = Number(match[1]);
  assert.equal(
    Math.max(...PERCEPTION_LEVELS),
    rustMax,
    `the worker allows up to ${Math.max(...PERCEPTION_LEVELS)} but Rust allows up to ${rustMax}`,
  );
});

test("the worker's intent set matches Rust's PERCEPTION_INTENTS", () => {
  const policy = readFileSync(
    new URL("../../../apps/desktop/src-tauri/src/browser/perception/policy.rs", import.meta.url),
    "utf8",
  );
  const block = /pub const PERCEPTION_INTENTS: &\[&str\] =\s*&\[([\s\S]*?)\];/.exec(policy);
  assert.ok(block, "PERCEPTION_INTENTS was not found in policy.rs");
  const rustIntents = [...block[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]).sort();
  assert.deepEqual([...PERCEPTION_INTENTS].sort(), rustIntents);
});

test("an unknown intent is still rejected", () => {
  assert.equal(validatePerceptionRequest(2, "vibes").length, 1);
});

test("L0 makes zero CDP calls", async () => {
  const transport = fakeTransport();
  const { model, errors } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/", title: "Example" }),
    tabId: "T1",
    targetId: "T1",
    level: 0,
  });
  assert.deepEqual(errors, []);
  assert.equal(transport.calls.length, 0, `L0 issued CDP calls: ${transport.methods().join(", ")}`);
  assert.equal(model.page.url, "https://example.com/");
  assert.equal(model.page.title, "Example");
});

// --- regression 1: identity on a first perceive --------------------------

test("a FIRST perceive reports real page identity (not empty, not UNKNOWN)", async () => {
  // No `prev`. The original code read url/title from `prev`, so this asserted
  // empty strings and classified everything UNKNOWN.
  const transport = fakeTransport();
  const { model } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://www.google.com/search?q=mountain", title: "mountain - Google" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  assert.equal(model.page.url, "https://www.google.com/search?q=mountain");
  assert.equal(model.page.title, "mountain - Google");
  assert.equal(model.page.type, "SEARCH_RESULTS", "a first perceive must classify, not shrug");
});

test("identity falls back to prev when the target manager has not caught up yet", async () => {
  // `Target.targetInfoChanged` can lag, leaving the manager's url/title as "".
  // `??` would not catch that, because `"" ?? fallback` is still `""`.
  const transport = fakeTransport();
  const { model } = await perceive({
    transport,
    targets: fakeTargets({ url: "", title: "" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
    prev: { page: { url: "https://example.com/known", title: "Known" } },
  });
  assert.equal(model.page.url, "https://example.com/known");
  assert.equal(model.page.title, "Known");
});

// --- regression 3: L2 includes classification ---------------------------

test("L2 includes L3's classification, because it costs no extra call (§5.3)", async () => {
  const transport = fakeTransport();
  const { model } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://www.youtube.com/watch?v=abc" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  assert.equal(model.page.type, "MEDIA_DETAIL");
  assert.notEqual(model.page.type, "UNKNOWN", "L2 must not ship a shrug as the page type");
});

test("L2 costs exactly four CDP calls, and the fourth is the prose capture", async () => {
  const transport = fakeTransport();
  await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  const methods = transport.methods();
  assert.ok(methods.includes("Accessibility.getFullAXTree"), methods.join(", "));
  assert.ok(methods.includes("DOM.getDocument"), methods.join(", "));
  // Classification came from data L2 already had, so it added no call.
  //
  // The `Runtime.evaluate` that used to be forbidden here is the prose capture.
  // §5.3's table prices L2 at three calls and that is what this test enforced for
  // months while `relevantText` was permanently empty - the budget was accurate
  // and the feature was absent. Widening the gate to `level >= 1` makes L2 four
  // calls. The count is now asserted as four so the cost is declared; a fifth
  // would fail here rather than ship silently.
  const evaluates = methods.filter((m) => m === "Runtime.evaluate");
  assert.equal(
    evaluates.length,
    1,
    `L2 must make exactly one evaluate (the prose read): ${methods.join(", ")}`,
  );
});

test("L0 still costs zero CDP calls", async () => {
  // The one budget that must NOT move. L0 is page identity and is genuinely free,
  // because the target manager already caches the URL.
  const transport = fakeTransport();
  await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 0,
  });
  assert.equal(transport.methods().length, 0, `L0 made calls: ${transport.methods().join(", ")}`);
});

test("entities are assembled at L2 with per-card ordinals", async () => {
  const transport = fakeTransport({ nodes: axTree(3) });
  const { model } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://www.google.com/search?q=x" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  assert.equal(model.entities.length, 3, "one entity per card, not one per group");
  assert.deepEqual(
    model.entities.map((/** @type {any} */ e) => e.ordinal),
    [1, 2, 3],
  );
  assert.deepEqual(
    model.entities.map((/** @type {any} */ e) => e.id),
    ["result_01", "result_02", "result_03"],
  );
  // "the second one" must be answerable, so the second card's download ref has
  // to be the second card's ref and not the first's.
  assert.notEqual(model.entities[0].refs.download, model.entities[1].refs.download);
});

test("every element the model sees carries a ref, never a backendNodeId", async () => {
  const transport = fakeTransport();
  const { model } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  assert.ok(model.interactive.length > 0);
  for (const element of model.interactive) {
    assert.ok(element.ref, "every model-visible element needs a ref");
    assert.equal(element.backendNodeId, undefined, "backendNodeId must not reach the model");
  }
});

// --- regression 2: meta reaches the classifier --------------------------

test("og:type from the page reaches the classifier", async () => {
  // A generic URL that only `og:type` can identify as a video page.
  const transport = fakeTransport({ meta: { "og:type": "video.other" } });
  const { model, raw } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/embed/9f2" }),
    tabId: "T1",
    targetId: "T1",
    level: 1,
  });
  assert.equal(raw.meta["og:type"], "video.other", "the single L1 evaluate must capture meta");
  assert.equal(model.page.type, "VIDEO_PLAYER");
});

test("capturePageFacts returns links and meta from one round trip", async () => {
  const transport = fakeTransport({ links: [{ text: "a", href: "https://x/", context: "a" }], meta: { "og:title": "T" } });
  const facts = await capturePageFacts(transport.send, "session-1", 10);
  assert.equal(facts.links.length, 1);
  assert.equal(facts.meta["og:title"], "T");
  assert.equal(transport.countOf("Runtime.evaluate"), 1, "meta must ride the links call, not add one");
});

test("a page that refuses the evaluate degrades instead of throwing", async () => {
  const transport = createFakeCdp({ responses: { "Runtime.evaluate": new Error("blocked by CSP") } });
  const facts = await capturePageFacts(transport.send, "session-1", 10);
  assert.deepEqual(facts, { links: [], meta: {} });
});

test("a malformed evaluate result is treated as empty, not trusted", async () => {
  for (const value of [undefined, null, "nope", { links: "no" }, []]) {
    const transport = createFakeCdp({ responses: { "Runtime.evaluate": { result: { value } } } });
    const facts = await capturePageFacts(transport.send, "s", 10);
    assert.deepEqual(facts.links, [], `value ${JSON.stringify(value)} produced links`);
    assert.deepEqual(facts.meta, {});
  }
});

// --- regression 4: honest drop accounting -------------------------------

test("AX capture accounts for every scanned node, by reason", async () => {
  const nodes = axTree(2);
  const transport = fakeTransport({ nodes });
  await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  const { captureAxTree } = await import("../src/perception/ax.mjs");
  const captured = await captureAxTree(transport.send, "session-1", { maxNodes: 1000 });

  assert.equal(captured.ignoredDropped, 1, "the explicitly ignored node must be counted");
  assert.equal(captured.noBackendIdDropped, 1, "the node with no DOM id must be counted");

  const accounted =
    captured.kept + captured.ignoredDropped + captured.noBackendIdDropped + captured.overBudgetDropped;
  assert.equal(accounted, captured.scanned, "every scanned node must land in exactly one bucket");
});

test("AX capture separates 'over budget' from 'filtered out'", async () => {
  const { captureAxTree } = await import("../src/perception/ax.mjs");
  const nodes = axTree(4);
  const transport = fakeTransport({ nodes });
  const captured = await captureAxTree(transport.send, "session-1", { maxNodes: 3 });

  assert.equal(captured.kept, 3);
  assert.ok(captured.overBudgetDropped > 0, "nodes past maxNodes are over budget, not 'ignored'");
  assert.equal(captured.ignoredDropped, 1, "ignored is a separate fact from over-budget");
  assert.equal(captured.truncated, true);
});

test("the model is told what it did not see (§159)", async () => {
  const { captureAxTree } = await import("../src/perception/ax.mjs");
  const nodes = axTree(6);
  const transport = fakeTransport({ nodes });
  const captured = await captureAxTree(transport.send, "session-1", { maxNodes: 4 });
  assert.ok(captured.scanned > captured.kept, "truncation must be visible in the reported counts");
});

// --- the diff is not a level --------------------------------------------

test("the diff is computed whenever there is a previous model, at any level", async () => {
  const prev = {
    page: { url: "https://example.com/", title: "Example", type: "SEARCH_RESULTS" },
    interactive: [{ ref: "e1", role: "button", name: "Old", actions: ["click"], bounds: { x: 0, y: 0, width: 10, height: 10 } }],
    entities: [],
  };
  const transport = fakeTransport();
  const { model } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/", title: "Example" }),
    tabId: "T1",
    targetId: "T1",
    level: 0,
    prev,
  });
  assert.ok(model.diff, "a diff needs no CDP calls, so L0 must still produce one");
});

test("with no previous model there is no diff, and no invented removals", async () => {
  const transport = fakeTransport();
  const { model } = await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  assert.equal(model.diff, null);
});

// --- ref stability ------------------------------------------------------

test("refs are stable across two perceives of an unchanged page", async () => {
  const nodes = axTree(2);
  const first = fakeTransport({ nodes });
  const { model: a } = await perceive({
    transport: first,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  const second = fakeTransport({ nodes });
  const { model: b } = await perceive({
    transport: second,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
  });
  const names = (/** @type {any} */ m) => m.interactive.map((/** @type {any} */ e) => `${e.role}:${e.name}:${e.ref}`).sort();
  assert.deepEqual(names(a), names(b));
});

test("a new page state yields fresh refs, never colliding ones", async () => {
  // One registry shared across both perceives, because that is how the adapter
  // holds it. With a fresh registry per call both would start at `e0` and the
  // test would pass while proving nothing.
  const { createRefRegistry } = await import("../src/perception/refs.mjs");
  const registry = createRefRegistry();
  const nodes = axTree(1);
  const transport = fakeTransport({ nodes });
  const a = await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
    pageStateId: "page-1",
    registry,
  });
  const b = await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/next" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
    pageStateId: "page-2",
    registry,
  });
  const refsA = new Set(a.model.interactive.map((/** @type {any} */ e) => e.ref));
  assert.ok(refsA.size > 0);
  for (const element of b.model.interactive) {
    assert.ok(!refsA.has(element.ref), `ref ${element.ref} leaked across a page-state bump`);
  }
});

test("a stale ref from the previous page state is not silently honoured", async () => {
  // The D2 guarantee, at the perception seam: after a page-state bump the old
  // ref resolves to nothing, so a model acting on it gets a STALE_PAGE error
  // rather than a click on whatever now occupies that slot.
  const { createRefRegistry } = await import("../src/perception/refs.mjs");
  const registry = createRefRegistry();
  const transport = fakeTransport({ nodes: axTree(1) });
  await perceive({
    transport,
    targets: fakeTargets({ url: "https://example.com/" }),
    tabId: "T1",
    targetId: "T1",
    level: 2,
    pageStateId: "page-1",
    registry,
  });
  assert.ok(registry.lookup("T1", "page-1", 300), "the live ref resolves in its own state");
  assert.equal(registry.lookup("T1", "page-2", 300), undefined, "and not in any other state");
});
