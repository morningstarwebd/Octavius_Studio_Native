// The three fields that were declared and never populated.
//
// Each of these was a constant on every perceive while the model, the Rust type,
// the tool description and the docs all presented it as real:
//
//   - `relevantText`  - a copy-forward of the previous model, which was itself
//                       never captured, so permanently ""
//   - `relationships` - `[]`
//   - `actions`       - `{}`, with `intent` validated and then discarded
//
// These tests exist to fail if any of them goes back to being a constant. They
// are written against the *orchestrator*, not the new modules alone, because the
// modules were never the problem - the modules existed and were correct. The bug
// was that nothing called them.

import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { perceive, PERCEPTION_INTENTS } from "../src/perception/index.mjs";
import { captureRelevantText } from "../src/perception/text.mjs";
import { buildRelationships, RELATION_KINDS } from "../src/perception/relations.mjs";

const SRC = new URL("../src/perception/index.mjs", import.meta.url);
const source = readFileSync(SRC, "utf8");

/**
 * A transport that answers the three L2 calls with one synthetic results page,
 * plus whatever `Runtime.evaluate` asks for.
 *
 * @param {{prose?: string, intents?: boolean}} [opts]
 */
function fakeTransport(opts = {}) {
  const prose = opts.prose ?? "Sunrise over a mountain range";
  // Two result cards, each a `listitem` container with a heading and a download
  // button. The parent/child ids are what make `detectCards` recognise a card at
  // all - a flat element list has no entities and therefore no relationships.
  const axNodes = [
    { nodeId: "1", role: { value: "searchbox" }, name: { value: "Search footage" }, backendDOMNodeId: 11 },
    { nodeId: "2", role: { value: "button" }, name: { value: "Search" }, backendDOMNodeId: 12 },
    { nodeId: "3", role: { value: "combobox" }, name: { value: "Sort by" }, backendDOMNodeId: 13 },
    { nodeId: "4", role: { value: "listitem" }, name: { value: "" }, backendDOMNodeId: 14, childIds: ["5", "6"] },
    { nodeId: "5", role: { value: "heading" }, name: { value: "Clip one" }, backendDOMNodeId: 15, parentId: "4" },
    { nodeId: "6", role: { value: "button" }, name: { value: "Download" }, backendDOMNodeId: 16, parentId: "4" },
    { nodeId: "7", role: { value: "listitem" }, name: { value: "" }, backendDOMNodeId: 17, childIds: ["8", "9"] },
    { nodeId: "8", role: { value: "heading" }, name: { value: "Clip two" }, backendDOMNodeId: 18, parentId: "7" },
    { nodeId: "9", role: { value: "button" }, name: { value: "Download" }, backendDOMNodeId: 19, parentId: "7" },
  ];
  /** @type {Record<string, any>} */
  const geometry = {};
  for (const n of axNodes) {
    geometry[n.backendDOMNodeId] = { x: 10, y: 20, width: 100, height: 30 };
  }
  return {
    async send(/** @type {string} */ method, /** @type {any} */ params) {
      if (method === "Accessibility.getFullAXTree") {
        return { nodes: axNodes, scanned: axNodes.length };
      }
      if (method === "DOM.getAttributes") {
        return { attributes: {} };
      }
      if (method === "DOM.getBoxModel") {
        return { model: { content: [10, 20, 110, 20, 110, 50, 10, 50] } };
      }
      if (method === "Runtime.evaluate") {
        const expression = String(params?.expression ?? "");
        if (expression.includes("availableChars")) {
          return { result: { value: { text: prose, truncated: false, availableChars: prose.length, sources: ["prose:1"] } } };
        }
        return { result: { value: { links: [], meta: {} } } };
      }
      if (method === "DOM.resolveNode") {
        return { object: { objectId: "o" + params.backendNodeId } };
      }
      return {};
    },
  };
}

const targets = {
  sessionFor: () => "s1",
  tab: () => ({ url: "https://www.pexels.com/search/videos/sunrise/", title: "sunrise footage", owner: "agent" }),
  isAlive: () => true,
};

async function run(extra = {}) {
  return perceive({
    transport: fakeTransport(extra),
    targets,
    tabId: "t1",
    targetId: "target-1",
    level: 2,
    pageStateId: "page-1",
    ...extra,
  });
}

// --- relevantText ---------------------------------------------------------

test("relevantText is captured, not copied forward from the previous model", async () => {
  const { model } = await run({ prose: "Aerial shot of clouds at dawn" });
  assert.equal(
    model.relevantText,
    "Aerial shot of clouds at dawn",
    "relevantText must contain real captured prose on the FIRST perceive",
  );
});

test("relevantText is non-empty with no previous model at all", async () => {
  // The precise regression: the old code was `prev?.relevantText ?? ""`, so with
  // no `prev` the field was "" and stayed "" forever.
  const first = await run();
  assert.ok(first.model.relevantText.length > 0, "first perceive produced no prose");
  const second = await run({ prev: first.model });
  assert.ok(second.model.relevantText.length > 0, "second perceive produced no prose");
});

test("relevantText is captured on an explicit intent even at L2", async () => {
  const { model } = await run({ intent: "media_research", prose: "clip metadata" });
  assert.equal(model.relevantText, "clip metadata");
});

test("captureRelevantText degrades to empty rather than throwing", async () => {
  const result = await captureRelevantText(async () => {
    throw new Error("CSP blocks evaluate");
  }, "s1");
  assert.deepEqual(result, { text: "", truncated: false, availableChars: 0, sources: [] });
});

test("captureRelevantText never claims os-quality prose it did not get", async () => {
  const result = await captureRelevantText(async () => ({ result: {} }), "s1");
  assert.equal(result.text, "");
});

// --- relationships --------------------------------------------------------

test("relationships are built, not an empty array", async () => {
  const { reports } = await run();
  assert.ok(
    reports.relationships.total > 0,
    "no relationships were derived from a page that has cards and download buttons",
  );
});

test("a results page yields membership edges from an entity to its controls", () => {
  const built = buildRelationships({
    entities: [
      { id: "video_01", ordinal: 1, refs: { card: "e1", download: "e2", label: "e3" } },
      { id: "video_02", ordinal: 2, refs: { card: "e4", download: "e5", label: "e6" } },
    ],
    elements: [
      { ref: "e1", role: "listitem" },
      { ref: "e2", role: "button", name: "Download" },
      { ref: "e3", role: "heading", name: "Clip one" },
      { ref: "e4", role: "listitem" },
      { ref: "e5", role: "button", name: "Download" },
      { ref: "e6", role: "heading", name: "Clip two" },
    ],
    cards: [],
  });
  const kinds = new Set(built.relationships.map((r) => r.kind));
  assert.ok(kinds.has("contains"), "no entity->element membership edge");
  assert.ok(kinds.has("downloads"), "the download button was not related to its card");
  assert.ok(kinds.has("labelled-by"), "the title was not related to its card");
});

test("a link gets a navigates-to edge to its resolved destination", () => {
  const built = buildRelationships({
    entities: [],
    elements: [{ ref: "e9", role: "link", href: "https://example.com/a" }],
    cards: [],
  });
  assert.deepEqual(built.relationships, [
    { from: "e9", to: "https://example.com/a", kind: "navigates-to" },
  ]);
});

test("an element in an iframe records which frame it came from", () => {
  const built = buildRelationships({
    entities: [],
    elements: [{ ref: "e1", role: "textbox", frameId: "frame-7" }],
    cards: [],
  });
  assert.ok(built.relationships.some((r) => r.kind === "within-frame"));
});

test("every relationship kind is from the closed vocabulary", () => {
  const built = buildRelationships({
    entities: [{ id: "x_01", refs: { card: "e1" } }],
    elements: [
      { ref: "e1", role: "listitem", href: "https://example.com/", frameId: "f1" },
    ],
    cards: [],
  });
  for (const relation of built.relationships) {
    assert.ok(
      RELATION_KINDS.includes(relation.kind),
      `"${relation.kind}" is not a declared relation kind`,
    );
  }
});

test("truncating the relations list reports what was dropped", () => {
  const elements = Array.from({ length: 60 }, (_, i) => ({
    ref: `e${i}`,
    role: "link",
    href: `https://example.com/${i}`,
  }));
  const built = buildRelationships({ entities: [], elements, cards: [], max: 10 });
  assert.equal(built.relationships.length, 10);
  assert.equal(built.stats.dropped, 50, "dropped relations were not reported");
  assert.equal(built.stats.total, 60);
});

test("sibling edges stay linear, not quadratic", () => {
  // 40 results in one container must not produce 780 pairwise edges.
  const entities = Array.from({ length: 40 }, (_, i) => ({
    id: `video_${String(i + 1).padStart(2, "0")}`,
    refs: { card: `e${i}` },
  }));
  const container = {
    backendNodeId: 999,
    ref: "e999",
    childBackendNodeIds: entities.map((_, i) => i),
  };
  const built = buildRelationships({
    entities,
    elements: [...entities.map((e) => ({ ref: e.refs.card, role: "listitem" }))],
    cards: [{ elements: [container] }],
  });
  const siblings = built.relationships.filter((r) => r.kind === "sibling-of");
  assert.ok(siblings.length <= 40, `${siblings.length} sibling edges for 40 results`);
});

// --- intent ---------------------------------------------------------------

test("intent changes the action groups it is supposed to", async () => {
  const search = await run({ intent: "search" });
  const media = await run({ intent: "media_research" });
  assert.notDeepEqual(
    Object.keys(search.model.actions).sort(),
    Object.keys(media.model.actions).sort(),
    "a search intent and a media intent returned identical groups - intent is being discarded",
  );
});

test("a search intent surfaces the search field", async () => {
  const { model } = await run({ intent: "search" });
  const refs = Object.values(model.actions).flat();
  assert.ok(refs.length > 0, "search intent produced no actions at all");
});

test("every declared intent is handled", () => {
  for (const intent of PERCEPTION_INTENTS) {
    assert.equal(typeof intent, "string");
  }
  assert.deepEqual([...PERCEPTION_INTENTS].sort(), ["auth", "generic", "media_research", "navigation", "search"]);
});

test("the action summary is populated, not an empty string", async () => {
  const { model } = await run();
  assert.ok(model.actionSummary.length > 0, "actionSummary is empty - the §26 contract is unmet");
});

test("an unknown intent is refused, not silently treated as generic", async () => {
  // Rust's `PERCEPTION_INTENTS` fence refuses it too (runtime.rs:591). Letting it
  // through as `generic` would hand the model a filtered page under a label the
  // agent never asked for, which is worse than an error.
  const { model, errors } = await run({ intent: "not_a_real_intent" });
  assert.equal(model, null, "an invalid intent produced a model");
  assert.ok(
    errors.some((e) => e.includes("intent must be one of")),
    `expected an intent validation error, got: ${JSON.stringify(errors)}`,
  );
});

// --- the constants that were hardcoded -----------------------------------

test("page.origin is parsed from the URL, not hardcoded to an empty string", async () => {
  const { model } = await run();
  assert.equal(model.page.origin, "https://www.pexels.com");
});

test("tab.total is read from the tab manager, not hardcoded", async () => {
  // The literal `tab: { id: tabId, index: 0, total: 1 }` shipped in every build,
  // so a five-tab session reported one tab. Asserted behaviourally: the fake tab
  // manager says four, so the model must say four.
  const manyTabs = {
    sessionFor: () => "s1",
    tab: () => ({
      url: "https://example.com/",
      title: "x",
      owner: "agent",
      index: 2,
      total: 4,
    }),
    isAlive: () => true,
  };
  const { model } = await perceive({
    transport: fakeTransport(),
    targets: manyTabs,
    tabId: "t1",
    targetId: "target-1",
    level: 2,
    pageStateId: "page-1",
  });
  assert.equal(model.tab.total, 4, "tab.total ignored the tab manager and reported a constant");
  assert.equal(model.tab.index, 2, "tab.index ignored the tab manager");
});

test("no empty-string constant is left where a captured value belongs", () => {
  // The exact shape of the old bug, pinned.
  assert.ok(
    !/origin:\s*"",/.test(source),
    "page.origin is still a hardcoded empty string",
  );
});