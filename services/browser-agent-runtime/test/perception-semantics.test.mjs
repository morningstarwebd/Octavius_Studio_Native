// Semantic-layer tests: refs, normalize (incl. the credential superset), diff,
// classify, entities, auth, and the page model + budgets.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { createRefRegistry, fingerprintOf, normName } from "../src/perception/refs.mjs";
import {
  classifyCredential,
  computeActions,
  isCredential,
  normalizeElement,
  normalizeElements,
} from "../src/perception/normalize.mjs";
import { diffPages, summarizeForModel } from "../src/perception/diff.mjs";
import { PAGE_TYPES, classifyPage, confidenceFor } from "../src/perception/classify.mjs";
import { assembleEntities, detectCards, emptyFields, mergeMediaSignals } from "../src/perception/entities.mjs";
import { detectAuth, detectCaptcha } from "../src/perception/auth.mjs";
import { TRUST_TAG, applyBudget, buildPageModel, estimateBytes } from "../src/perception/page-model.mjs";

/** Read a source file with comments stripped, for source-level invariants. */
/** @param {string} relativePath */
function sourceOf(relativePath) {
  return readFileSync(new URL(relativePath, import.meta.url), "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/^[ \t]*\/\/.*$/gm, "");
}

// --- refs.mjs -------------------------------------------------------------

test("refs: the same node in the same page state gets the same ref", () => {
  // This single property is what turns D3's 200-added/200-removed storm into an
  // empty diff.
  const registry = createRefRegistry();
  const first = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "button|save|click" });
  const second = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "button|save|click" });
  assert.equal(first.ref, second.ref);
  assert.equal(second.ref, first.ref);
});

test("refs: different nodes get different refs", () => {
  const registry = createRefRegistry();
  const a = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "a" });
  const b = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 12, fingerprint: "b" });
  assert.notEqual(a.ref, b.ref);
});

test("refs: a page-state bump invalidates every ref for that state", () => {
  // §5.2: a ref is dead across a page-state change, and dies wholesale.
  const registry = createRefRegistry();
  const old = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "a" });
  registry.get({ tabId: "t1", pageStateId: "page-2", backendNodeId: 11, fingerprint: "a" });
  assert.equal(registry.byRef("t1", "page-1", old.ref)?.ref, old.ref, "the old state is still intact until invalidated");
  registry.invalidate("t1", "page-1");
  assert.equal(registry.byRef("t1", "page-1", old.ref), undefined, "every ref for the old state died");
  assert.equal(registry.all("t1", "page-2").length, 1, "the new state is unaffected");
});

test("refs: two tabs have independent registries", () => {
  const registry = createRefRegistry();
  const a = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "a" });
  const b = registry.get({ tabId: "t2", pageStateId: "page-1", backendNodeId: 11, fingerprint: "a" });
  assert.notEqual(a.ref, b.ref, "the same node in another tab is another element");
  registry.invalidateTab("t1");
  assert.equal(registry.all("t1", "page-1").length, 0);
  assert.equal(registry.all("t2", "page-1").length, 1, "invalidating one tab must not touch another");
});

test("refs: lookup by backendNodeId and by ref agree", () => {
  const registry = createRefRegistry();
  const record = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "a" });
  assert.equal(registry.lookup("t1", "page-1", 11)?.ref, record.ref);
  assert.equal(registry.byRef("t1", "page-1", record.ref)?.backendNodeId, 11);
});

test("refs: rebase preserves the model-visible ref after a soft re-render", () => {
  // React replaced the node. From the model's point of view the control did not
  // change, so the ref must not — otherwise the model has to re-learn something
  // it already knows.
  const registry = createRefRegistry();
  const original = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "button|save|click" });
  const rebased = registry.rebase("t1", "page-1", original, { backendNodeId: 99 });
  assert.equal(rebased?.ref, original.ref, "the ref is preserved across a soft re-render");
  assert.equal(rebased?.backendNodeId, 99, "the join key moved");
  assert.equal(registry.lookup("t1", "page-1", 11), undefined, "the old node is gone");
  assert.equal(registry.lookup("t1", "page-1", 99)?.ref, original.ref);
});

test("refs: rebase refuses when the target slot is occupied", () => {
  // Silently orphaning another element would make a later click land on the
  // wrong control, which is the one failure this whole system must not have.
  const registry = createRefRegistry();
  const a = registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "a" });
  registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 99, fingerprint: "b" });
  assert.equal(registry.rebase("t1", "page-1", a, { backendNodeId: 99 }), null);
  assert.equal(registry.lookup("t1", "page-1", 99)?.fingerprint, "b", "the occupant is untouched");
});

test("refs: rebase on an unknown record returns null rather than inventing one", () => {
  const registry = createRefRegistry();
  const ghost = /** @type {any} */ ({ ref: "e99", backendNodeId: 11, tabId: "t9", pageStateId: "page-9" });
  assert.equal(registry.rebase("t9", "page-9", ghost, { backendNodeId: 5 }), null);
});

test("refs: a fingerprint is stable across whitespace, case and action order", () => {
  const a = fingerprintOf({ role: "Button", name: "  Sign   In ", actions: ["type", "clear"] });
  const b = fingerprintOf({ role: "button", name: "sign in", actions: ["clear", "type"] });
  assert.equal(a, b, "identity must not depend on formatting");
  assert.equal(normName("  A   B "), "a b");
});

test("refs: different roles or names are different fingerprints", () => {
  assert.notEqual(
    fingerprintOf({ role: "button", name: "Save", actions: ["click"] }),
    fingerprintOf({ role: "link", name: "Save", actions: ["click"] }),
  );
  assert.notEqual(
    fingerprintOf({ role: "button", name: "Save", actions: ["click"] }),
    fingerprintOf({ role: "button", name: "Cancel", actions: ["click"] }),
  );
});

test("refs: byFingerprint finds a re-acquirable element", () => {
  const registry = createRefRegistry();
  registry.get({ tabId: "t1", pageStateId: "page-1", backendNodeId: 11, fingerprint: "button|download|click" });
  const found = registry.byFingerprint("t1", "page-1", "button|download|click");
  assert.equal(found?.backendNodeId, 11);
  assert.equal(registry.byFingerprint("t1", "page-1", "button|nothing|click"), undefined);
});

// --- normalize.mjs: the credential superset (D12) -------------------------

test("normalize: the credential classifier is a superset of the old one (D12)", () => {
  // Each of these is a real credential field that `observe.mjs` missed because
  // it only checked `type === 'password'` and a narrow name regex.
  const cases = [
    [{ role: "textbox" }, { type: "password" }, "password"],
    [{ role: "SecureTextField" }, { type: "text" }, "password"],
    [{ role: "textbox" }, { autocomplete: "one-time-code" }, "otp"],
    [{ role: "textbox" }, { autocomplete: "current-password" }, "password"],
    [{ role: "textbox" }, { autocomplete: "new-password" }, "password"],
    [{ role: "textbox" }, { name: "otp" }, "otp"],
    [{ role: "textbox" }, { name: "One Time Code" }, "otp"],
    [{ role: "textbox" }, { name: "2fa" }, "otp"],
    [{ role: "textbox" }, { name: "mfa_code" }, "otp"],
    [{ role: "textbox" }, { name: "verification code" }, "otp"],
    [{ role: "textbox" }, { name: "recovery code" }, "mfa"],
    [{ role: "textbox" }, { name: "cvv" }, "cvc"],
    [{ role: "textbox" }, { name: "cvc" }, "cvc"],
    [{ role: "textbox" }, { name: "card number" }, "card"],
    [{ role: "textbox" }, { name: "security code" }, "otp"],
    [{ role: "textbox" }, { name: "password" }, "password"],
    [{ role: "textbox" }, { ariaLabel: "Enter your PIN" }, "none"],
    [{ role: "textbox" }, { autocomplete: "cc-number" }, "card"],
    [{ role: "textbox" }, { autocomplete: "cc-csc" }, "cvc"],
  ];
  for (const [axNode, dom, expected] of cases) {
    assert.equal(
      classifyCredential(axNode, dom),
      expected,
      `classify(${JSON.stringify(axNode)}, ${JSON.stringify(dom)}) should be ${expected}`,
    );
  }
});

test("normalize: an ordinary field is not a credential", () => {
  for (const dom of [
    { type: "text", name: "email" },
    { type: "text", id: "search" },
    { type: "search", ariaLabel: "Search" },
    { type: "text", name: "username" },
    { tag: "div", role: "button", name: "Download" },
  ]) {
    assert.equal(classifyCredential({ role: "textbox" }, dom), "none", JSON.stringify(dom));
    assert.equal(isCredential({ role: "textbox" }, dom), false);
  }
});

test("normalize: a credential field's name is reduced to its class and its value is absent", () => {
  // §102 satisfied by construction: the value is not redacted, it is not there.
  const element = normalizeElement(
    { role: "SecureTextField", name: "Password", value: "hunter2", backendDOMNodeId: 11 },
    { type: "password" },
    { x: 0, y: 0, width: 100, height: 20, centerX: 50, centerY: 10, visible: true },
  );
  assert.equal(element.credential, "password");
  assert.equal(element.name, "password field", "the name is the class, not the label");
  assert.equal(element.value, null);
  assert.equal("value" in element && element.value === "hunter2", false);
  assert.ok(!JSON.stringify(element).includes("hunter2"), "the value must not survive serialisation");
});

test("normalize: a non-credential field keeps its value", () => {
  const element = normalizeElement(
    { role: "textbox", name: "Search", value: "mountains", backendDOMNodeId: 11 },
    { type: "search" },
    { x: 0, y: 0, width: 100, height: 20, centerX: 50, centerY: 10, visible: true },
  );
  assert.equal(element.credential, "none");
  assert.equal(element.value, "mountains");
  assert.equal(element.name, "Search");
});

test("normalize: three HTML shapes of a button normalise identically", () => {
  const box = { x: 0, y: 0, width: 80, height: 30, centerX: 40, centerY: 15, visible: true };
  const fromAx = (/** @type {string} */ role, /** @type {number} */ backendNodeId) =>
    normalizeElement({ role, name: "Download", backendDOMNodeId: backendNodeId }, {}, box);
  // §18: <button>, <a href> and <div role=button> must all arrive as a button.
  assert.equal(fromAx("button", 11).role, "button");
  assert.equal(fromAx("link", 12).role, "link");
  const div = normalizeElement({ role: "generic", name: "Download", backendDOMNodeId: 13 }, { role: "button" }, box);
  assert.equal(div.role, "button", "an explicit role= attribute must win over the AX 'generic'");
  assert.deepEqual(div.actions, ["click"]);
});

test("normalize: actions are derived from the role", () => {
  const box = { x: 0, y: 0, width: 10, height: 10, centerX: 5, centerY: 5, visible: true };
  const el = (/** @type {string} */ role, /** @type {any} */ [props] = [{}]) =>
    normalizeElement({ role, name: "x", backendDOMNodeId: 1, properties: props }, {}, box);
  assert.deepEqual(el("textbox").actions, ["type", "clear"]);
  assert.deepEqual(el("checkbox").actions, ["check", "uncheck"]);
  assert.deepEqual(el("slider").actions, ["set"]);
  assert.deepEqual(el("combobox").actions, ["select", "type"]);
  assert.deepEqual(el("heading").actions, []);
});

test("normalize: a disabled control offers no actions", () => {
  // The model should learn "the Download button became disabled" from the diff,
  // not from a click that silently does nothing (§89).
  const box = { x: 0, y: 0, width: 10, height: 10, centerX: 5, centerY: 5, visible: true };
  const element = normalizeElement(
    { role: "button", name: "Download", backendDOMNodeId: 1, properties: { disabled: true } },
    {},
    box,
  );
  assert.deepEqual(element.actions, []);
  assert.equal(element.enabled, false);
});

test("normalize: a link with a download attribute offers download", () => {
  assert.deepEqual(
    computeActions("link", { hasDownload: true }, {}),
    ["click", "download"],
  );
});

test("normalize: an element with no geometry is not visible", () => {
  const element = normalizeElement({ role: "button", name: "Hidden", backendDOMNodeId: 1 }, {}, undefined);
  assert.equal(element.visible, false);
  assert.equal(element.bounds, null);
});

test("normalize: an oversized box drops confidence to low", () => {
  const element = normalizeElement({ role: "button", name: "Huge", backendDOMNodeId: 1 }, {}, {
    x: 0, y: 0, width: 5000, height: 4000, centerX: 2500, centerY: 2000, visible: true, oversized: true,
  });
  assert.equal(element.confidence, "low");
});

test("normalizeElements: nodes with no box are dropped", () => {
  const axNodes = [
    { role: "button", name: "Visible", backendDOMNodeId: 1 },
    { role: "button", name: "Gone", backendDOMNodeId: 2 },
  ];
  const geometry = new Map([[1, { x: 0, y: 0, width: 5, height: 5, centerX: 2, centerY: 2, visible: true }]]);
  const out = normalizeElements(axNodes, new Map(), geometry);
  assert.equal(out.length, 1);
  assert.equal(out[0].name, "Visible");
});

test("normalize: this module emits no model instructions and no network calls", () => {
  const source = sourceOf("../src/perception/normalize.mjs");
  assert.doesNotMatch(source, /fetch\(|https?:\/\/api|model|llm/i);
});

// --- diff.mjs: the storm regression ---------------------------------------

/**
 * @param {string[]} refs
 * @param {Record<string, any>} [overrides]
 */
function modelWith(refs, overrides = {}) {
  return {
    interactive: refs.map((ref) => ({ ref, name: `el ${ref}`, enabled: true, visible: true, ...overrides })),
    page: { url: "https://x/", type: "SEARCH_RESULTS" },
    entities: [],
    relevantText: "same",
    ...overrides,
  };
}

test("diff: inserting at the top yields 1 added and 0 removed (the D3 storm)", () => {
  // The whole point of §5.1. Positional diffing would report 201 added and
  // 200 removed here.
  const before = modelWith(Array.from({ length: 200 }, (_, i) => `e${i}`));
  const after = modelWith(["eNEW", ...Array.from({ length: 200 }, (_, i) => `e${i}`)]);
  const diff = diffPages(before, after);
  assert.deepEqual(diff.added, ["eNEW"]);
  assert.deepEqual(diff.removed, []);
  assert.deepEqual(diff.changed, []);
});

test("diff: an unchanged page produces an empty diff", () => {
  const model = modelWith(["e1", "e2"]);
  const diff = diffPages(model, modelWith(["e1", "e2"]));
  assert.deepEqual(diff.added, []);
  assert.deepEqual(diff.removed, []);
  assert.deepEqual(diff.changed, []);
  assert.equal(diff.textChanged, false);
  assert.equal(summarizeForModel(diff), "nothing changed");
});

test("diff: a newly added element is `added`, never also `changed`", () => {
  const diff = diffPages(modelWith(["e1"]), modelWith(["e1", "e2"]));
  assert.deepEqual(diff.added, ["e2"]);
  assert.deepEqual(diff.changed, [], "double-counting an addition as a change misleads the model");
});

test("diff: `changed` names the fields that actually flipped", () => {
  const before = modelWith(["e1"], { enabled: true });
  const after = modelWith(["e1"], { enabled: false });
  const diff = diffPages(before, after);
  assert.equal(diff.changed.length, 1);
  assert.deepEqual(diff.changed[0].fields, ["enabled"]);
  assert.match(summarizeForModel(diff, { nameOf: () => "Download" }), /Download \(enabled\)/);
});

test("diff: action order does not count as a change", () => {
  const before = modelWith(["e1"], { actions: ["type", "clear"] });
  const after = modelWith(["e1"], { actions: ["clear", "type"] });
  assert.deepEqual(diffPages(before, after).changed, []);
});

test("diff: sub-pixel bounds jitter is not a change, a real move is", () => {
  const before = modelWith(["e1"], { bounds: { x: 10, y: 10, width: 50, height: 20 } });
  const jitter = modelWith(["e1"], { bounds: { x: 10.4, y: 10, width: 50, height: 20 } });
  const moved = modelWith(["e1"], { bounds: { x: 400, y: 10, width: 50, height: 20 } });
  assert.deepEqual(diffPages(before, jitter).changed, [], "font-load jitter must not be reported");
  assert.deepEqual(diffPages(before, moved).changed[0].fields, ["bounds"]);
});

test("diff: navigation and a page-type change are reported distinctly", () => {
  const before = modelWith(["e1"]);
  const after = modelWith(["e1"], { page: { url: "https://y/", type: "MEDIA_DETAIL" } });
  const diff = diffPages(before, after);
  assert.equal(diff.navigation, true);
  assert.equal(diff.pageTypeChanged, true);
  assert.match(summarizeForModel(diff), /navigated/);
});

test("diff: entities are tracked by id, not position", () => {
  const before = { ...modelWith([]), entities: [{ id: "result_01" }, { id: "result_02" }] };
  const after = { ...modelWith([]), entities: [{ id: "result_01" }, { id: "result_03" }] };
  const diff = diffPages(before, after);
  assert.deepEqual(diff.entitiesAdded, ["result_03"]);
  assert.deepEqual(diff.entitiesRemoved, ["result_02"]);
});

test("diff: a first perceive (no previous model) reports no removals", () => {
  const diff = diffPages(null, modelWith(["e1", "e2"]));
  assert.deepEqual(diff.added, ["e1", "e2"]);
  assert.deepEqual(diff.removed, []);
});

test("summarizeForModel is compact and bounded", () => {
  const many = Array.from({ length: 50 }, (_, i) => ({ ref: `e${i}`, fields: ["enabled"] }));
  const summary = summarizeForModel({ added: [], removed: [], changed: many, textChanged: false, navigation: false, pageTypeChanged: false, entitiesAdded: [], entitiesRemoved: [] });
  assert.ok(summary.length < 300, `summary is ${summary.length} chars — that is a re-dump, not a summary`);
  assert.match(summary, /and 45 more/);
});

// --- classify.mjs ---------------------------------------------------------

test("classify: PAGE_TYPES is the documented closed set", () => {
  assert.equal(PAGE_TYPES.length, 16);
  for (const expected of ["SEARCH_RESULTS", "MEDIA_DETAIL", "LOGIN", "VIDEO_PLAYER", "UNKNOWN"]) {
    assert.ok(PAGE_TYPES.includes(/** @type {any} */ (expected)), `missing ${expected}`);
  }
});

test("classify: a login URL is LOGIN with high confidence", () => {
  const result = classifyPage({ url: "https://accounts.example.com/login?next=/home", axTree: [] });
  assert.equal(result.type, "LOGIN");
  assert.equal(result.confidence, "high");
  assert.ok(result.signals.length > 0, "every classification must be auditable");
});

test("classify: a search engine with a query is SEARCH_RESULTS", () => {
  const result = classifyPage({ url: "https://www.google.com/search?q=city+skyline+footage", axTree: [] });
  assert.equal(result.type, "SEARCH_RESULTS");
  assert.equal(result.confidence, "high");
});

test("classify: a search landmark plus a list of results is SEARCH_RESULTS", () => {
  const axTree = [
    { role: "search" }, { role: "list" },
    ...Array.from({ length: 6 }, () => ({ role: "listitem" })),
  ];
  const result = classifyPage({ url: "https://example.com/browse", axTree });
  assert.equal(result.type, "SEARCH_RESULTS");
  assert.ok(result.signals.includes("ax:search-landmark+listitems"));
});

test("classify: a media detail URL on a known host is MEDIA_DETAIL", () => {
  const result = classifyPage({ url: "https://www.youtube.com/watch?v=abc", axTree: [] });
  assert.equal(result.type, "MEDIA_DETAIL");
});

test("classify: og:type beats a weak title heuristic", () => {
  const result = classifyPage({
    url: "https://example.com/thing",
    title: "Sign in to continue",
    dom: { meta: { "og:type": "video.other" } },
    axTree: [],
  });
  assert.equal(result.type, "VIDEO_PLAYER", "og:type is a stronger signal than the title");
});

test("classify: an ambiguous page is UNKNOWN with low confidence, never a guess", () => {
  // §55: the classifier is allowed to say it does not know.
  const result = classifyPage({ url: "https://example.com/x", title: "Untitled", axTree: [] });
  assert.equal(result.type, "UNKNOWN");
  assert.equal(result.confidence, "low");
  assert.equal(confidenceFor(result), "low");
});

test("classify: an article shape is reported at low confidence", () => {
  const axTree = [{ role: "heading" }, ...Array.from({ length: 4 }, () => ({ role: "paragraph" }))];
  const result = classifyPage({ url: "https://example.com/post", axTree });
  assert.equal(result.type, "ARTICLE");
  assert.equal(result.confidence, "low");
});

test("classify: no input at all is UNKNOWN, not a crash", () => {
  assert.equal(classifyPage().type, "UNKNOWN");
  assert.equal(classifyPage({}).type, "UNKNOWN");
});

// --- entities.mjs ---------------------------------------------------------

/**
 * @param {number} count
 */
function cardElements(count) {
  const out = [];
  for (let i = 0; i < count; i += 1) {
    out.push({
      backendNodeId: 100 + i,
      role: "listitem",
      name: `Result ${i + 1}`,
      childRoles: ["link", "button", "image"],
      childBackendNodeIds: [200 + i, 300 + i],
      parentId: "results",
    });
    out.push({ backendNodeId: 200 + i, role: "link", name: `Title ${i + 1}`, actions: ["click"] });
    out.push({
      backendNodeId: 300 + i,
      role: "button",
      name: "Download",
      actions: ["click"],
    });
  }
  return out;
}

test("entities: repeated sibling structure becomes cards with stable ordinals", () => {
  const elements = cardElements(5);
  const cards = detectCards(elements);
  assert.equal(cards.length, 1, "all five share one structural signature");
  assert.equal(cards[0].elements.length, 5);

  const entities = assembleEntities(cards, elements, {
    refOf: (id) => `e${id}`,
  });
  assert.equal(entities.length, 5);
  assert.deepEqual(entities.map((e) => e.ordinal), [1, 2, 3, 4, 5]);
  // Ordinals are what "the second one" resolves against, so they must be stable.
  assert.deepEqual(
    assembleEntities(cards, elements, { refOf: (id) => `e${id}` }).map((e) => e.id),
    entities.map((e) => e.id),
  );
});

test("entities: the second result's Download ref belongs to the second entity", () => {
  // §22: the model must be able to say `result_02 → download → e302` rather
  // than guessing which Download is "the second one".
  const elements = cardElements(3);
  const entities = assembleEntities(detectCards(elements), elements, { refOf: (id) => `e${id}` });
  assert.equal(entities[0].refs.download, "e300");
  assert.equal(entities[1].refs.download, "e301");
  assert.equal(entities[2].refs.download, "e302");
  assert.equal(entities[1].refs.open, "e201");
});

test("entities: a lone element is not a card", () => {
  // A "card" of one is just an element. Reporting it as a result would make the
  // model count things that are not results.
  const single = [{ backendNodeId: 1, role: "listitem", childRoles: ["link"], childBackendNodeIds: [] }];
  assert.deepEqual(detectCards(single), []);
});

test("entities: an unexposed media field is null and unverified, never guessed (§50)", () => {
  const entities = assembleEntities(detectCards(cardElements(2)), cardElements(2), { refOf: (id) => `e${id}` });
  for (const field of ["title", "creator", "duration", "resolution"]) {
    assert.deepEqual(entities[0].fields[field], { value: null, verified: false }, `${field} must not be invented`);
  }
});

test("entities: only exposed fields are marked verified", () => {
  const elements = cardElements(2);
  const entities = mergeMediaSignals(
    assembleEntities(detectCards(elements), elements, { refOf: (id) => `e${id}` }),
    // Keyed by entity id: a signal belongs to the card that exposed it.
    { result_01: { duration: "08:14", creator: "Aperture Vision" } },
  );
  assert.deepEqual(entities[0].fields.duration, { value: "08:14", verified: true });
  assert.deepEqual(entities[0].fields.resolution, { value: null, verified: false });
  // The card's own link text is a better label than a site-wide creator string,
  // because it names THIS result rather than the site.
  assert.equal(entities[0].label, "Title 1");
  assert.deepEqual(entities[0].fields.creator, { value: "Aperture Vision", verified: true });
  // The second card exposed nothing, so it must stay entirely unverified.
  assert.deepEqual(entities[1].fields.duration, { value: null, verified: false });
});

test("entities: a page-level signal is never stamped onto every card (§50)", () => {
  // The bug: `mergeMediaSignals(entities, {duration})` applied one page-wide
  // value to all twenty results, asserting all twenty had that duration.
  //
  // The cast is deliberate and is the point of the test: this is exactly the
  // wrong shape the old flat signature invited, and it must now be inert.
  const elements = cardElements(3);
  const wrongShape = /** @type {any} */ ({ duration: "08:14" });
  const entities = mergeMediaSignals(
    assembleEntities(detectCards(elements), elements, { refOf: (id) => `e${id}` }),
    wrongShape,
  );
  for (const entity of entities) {
    assert.deepEqual(
      entity.fields.duration,
      { value: null, verified: false },
      `entity ${entity.id} was told a duration it never exposed`,
    );
  }
});

test("entities: emptyFields covers every media field as unverified", () => {
  const fields = emptyFields();
  assert.ok(Object.keys(fields).length >= 8);
  for (const [name, field] of Object.entries(fields)) {
    assert.deepEqual(field, { value: null, verified: false }, `${name} must start unverified`);
  }
});

// --- auth.mjs -------------------------------------------------------------

test("auth: a password field means required, and the signal says so", () => {
  const result = detectAuth({ elements: [{ credential: "password" }], url: "https://x.com/" });
  assert.equal(result.state, "required");
  assert.ok(result.signals.some((s) => s.includes("password")));
});

test("auth: a CAPTCHA outranks everything else", () => {
  // No amount of credential work gets past a challenge, so reporting `required`
  // would send the agent down the wrong path.
  const result = detectAuth({
    elements: [{ credential: "password" }],
    dom: { iframeSrcs: ["https://www.google.com/recaptcha/api2/anchor"] },
    url: "https://x.com/login",
  });
  assert.equal(result.state, "captcha_required");
  assert.ok(result.signals.some((s) => s.includes("recaptcha")));
});

test("auth: a sign-out control means authenticated", () => {
  const result = detectAuth({ axTree: [{ role: "button", name: "Sign out" }], url: "https://x.com/" });
  assert.equal(result.state, "authenticated");
});

test("auth: an account URL with no credential field is authenticated at low cost", () => {
  const result = detectAuth({ axTree: [], url: "https://x.com/account/settings" });
  assert.equal(result.state, "authenticated");
});

test("auth: an auth URL with no field is required", () => {
  assert.equal(detectAuth({ axTree: [], url: "https://x.com/signin" }).state, "required");
});

test("auth: a SecureTextField in the AX tree is required even without elements", () => {
  const result = detectAuth({ axTree: [{ role: "SecureTextField", name: "Password" }], url: "https://x.com/" });
  assert.equal(result.state, "required");
});

test("auth: an ordinary page is `none`, not `unknown`", () => {
  // Most pages are not login pages. Saying so lets the agent keep working
  // instead of re-asking the user about a page that never needed them.
  const result = detectAuth({ axTree: [{ role: "heading" }], url: "https://x.com/article" });
  assert.equal(result.state, "none");
  assert.deepEqual(result.signals, ["no-auth-signal"]);
});

test("auth: every state carries signals (the decision must be auditable)", () => {
  const inputs = [
    { elements: [{ credential: "otp" }], url: "https://x.com/" },
    { axTree: [{ role: "button", name: "Log out" }], url: "https://x.com/" },
    { dom: { hasRecaptchaScript: true }, url: "https://x.com/" },
    { axTree: [], url: "https://x.com/article" },
  ];
  for (const input of inputs) {
    const result = detectAuth(input);
    assert.ok(result.signals.length > 0, `${result.state} carried no signals`);
  }
});

test("auth: detectCaptcha finds widget markers as well as script srcs", () => {
  assert.equal(detectCaptcha({ axTree: [{ role: "iframe", name: "reCAPTCHA" }] }).present, true);
  assert.equal(detectCaptcha({ dom: { hasRecaptchaScript: true } }).present, true);
  assert.equal(detectCaptcha({ axTree: [{ role: "heading", name: "Hello" }] }).present, false);
});

// --- page-model.mjs -------------------------------------------------------

test("page model: trust is stamped exactly once (the D5 regression)", () => {
  const model = buildPageModel({ session: { sessionId: "s" }, tab: { id: "t1" }, page: {} });
  assert.equal(model.trust, TRUST_TAG);
  const serialised = JSON.stringify(model);
  assert.equal(serialised.split("untrusted-web-content").length - 1, 1, "trust must appear exactly once");
});

test("page model: the legacy flat shape is gone", () => {
  // The D5 defect was that the wire carried 17 fields and Rust declared 14, so
  // serde dropped `trust` and `delta` silently.
  const model = buildPageModel({ session: { sessionId: "s" }, tab: { id: "t1" }, page: {} });
  for (const legacy of ["session_id", "surface_id", "page_state_id", "active_tab_id", "relevant_text", "changed_since_previous_state", "auth_state"]) {
    assert.equal(legacy in model, false, `legacy field ${legacy} must not survive into PageModel v2`);
  }
  assert.ok("page" in model && "authentication" in model && "budget" in model);
});

test("budget: truncation is declared, never silent (§159)", () => {
  // Silently dropping is how an agent concludes "there were only 12 results".
  const elements = Array.from({ length: 500 }, (_, i) => ({ ref: `e${i}`, name: `el ${i}`, actions: [] }));
  const model = buildPageModel({ session: {}, tab: { id: "t1" }, page: {}, elements });
  assert.equal(model.interactive.length, 200);
  assert.equal(model.budget.truncated, true);
  assert.equal(model.budget.droppedElements, 300);
  assert.equal(model.budget.elementsEmitted, 200, "the emitted count must be the honest one");
});

test("budget: an untruncated model does not claim truncation", () => {
  const model = buildPageModel({ session: {}, tab: { id: "t1" }, page: {}, elements: [{ ref: "e1" }] });
  assert.equal(model.budget.truncated, false);
  assert.equal(model.budget.droppedElements, undefined);
});

test("budget: the byte cap warns rather than slicing invalid JSON", () => {
  const elements = Array.from({ length: 150 }, (_, i) => ({
    ref: `e${i}`, name: "a fairly long accessible name ".repeat(4), actions: ["click"], bounds: { x: i, y: i },
  }));
  const model = applyBudget(buildPageModel({ session: {}, tab: { id: "t1" }, page: {}, elements }), {
    maxPageModelBytes: 500,
  });
  assert.equal(model.budget.truncated, true);
  assert.doesNotThrow(() => JSON.parse(JSON.stringify(model)), "the model must stay serialisable");
});

test("budget: a per-group cap is itself declared as a truncation", () => {
  const model = buildPageModel({
    session: {}, tab: { id: "t1" }, page: {},
    actions: { SEARCH: Array.from({ length: 100 }, (_, i) => `e${i}`) },
  });
  assert.equal(model.actions.SEARCH.length, 24);
  assert.equal(model.budget.truncated, true, "a model told of 24 must be told there were more");
});

test("budget: long names are truncated with an ellipsis", () => {
  const model = buildPageModel({
    session: {}, tab: { id: "t1" }, page: {},
    elements: [{ ref: "e1", name: "x".repeat(400), actions: [] }],
  });
  assert.equal(model.interactive[0].name.length, 160);
  assert.ok(model.interactive[0].name.endsWith("…"));
});

test("budget: frames beyond the cap are stripped and confidence dropped", () => {
  const elements = Array.from({ length: 10 }, (_, i) => ({ ref: `e${i}`, name: "x", actions: [], frameId: `F${i}`, confidence: "high" }));
  const model = buildPageModel({ session: {}, tab: { id: "t1" }, page: {}, elements });
  const withFrame = model.interactive.filter((e) => e.frameId);
  assert.ok(withFrame.length <= 4, "at most four frames may be reported");
  for (const element of model.interactive) {
    if (!element.frameId) assert.equal(element.confidence, "low", "an unresolvable frame must be low confidence");
  }
});

test("page model: a diff is carried at every level, because it is free", () => {
  // Was "a diff is only carried at L4", pinning a gate that made the diff
  // unreachable: there is no perception level 4 (Correction 6 — L4 is Agent X
  // reasoning), so `level >= 4` meant the diff was never emitted at all. It
  // costs no CDP calls, so the only honest condition is "is there a previous
  // model to compare against".
  const diff = { added: ["e1"], removed: [], changed: [], textChanged: false, navigation: false, pageTypeChanged: false, entitiesAdded: [], entitiesRemoved: [] };
  for (const level of [0, 1, 2, 3]) {
    assert.ok(
      buildPageModel({ session: {}, tab: { id: "t1" }, page: {}, level, diff }).diff,
      `level ${level} dropped the diff`,
    );
  }
  assert.equal(buildPageModel({ session: {}, tab: { id: "t1" }, page: {}, level: 2 }).diff, null);
});

test("page model: relevantText is bounded", () => {
  const model = buildPageModel({ session: {}, tab: { id: "t1" }, page: {}, relevantText: "y".repeat(20000) });
  assert.equal(model.relevantText.length, 6000);
});

test("estimateBytes survives a circular value rather than throwing", () => {
  const circular = /** @type {any} */ ({ name: "x" });
  circular.self = circular;
  assert.equal(estimateBytes(circular), 0);
});
