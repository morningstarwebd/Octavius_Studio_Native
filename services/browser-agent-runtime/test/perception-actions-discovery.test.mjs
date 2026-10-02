// C22 - `perception/actions.mjs`: intent filtering.
//
// The defect this kills: sending a flat 200-element inventory to the model
// because it is easier than deciding what matters. Eight of those elements are
// the search field, the submit button, the filters and the results; the other 192
// are navigation the agent will never touch, and they crowd out the eight in the
// context window.
//
// The two honesty rules are tested as carefully as the filtering itself, because
// a filter that silently hides the one button that mattered is worse than
// sending everything.

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  ACTION_GROUPS,
  DEFAULT_GROUP_CAP,
  capPerGroup,
  discoverActions,
  filterByIntent,
  groupOf,
  selectForIntent,
  summarizeActions,
} from "../src/perception/actions.mjs";

/** @param {Partial<import("../src/perception/actions.mjs").Element>} over */
const el = (over) => ({
  ref: "e0",
  role: "button",
  name: "Thing",
  actions: ["click"],
  visible: true,
  enabled: true,
  bounds: { x: 0, y: 0, width: 80, height: 24 },
  ...over,
});

/** A realistic search-results page. */
function searchPage() {
  return [
    el({ ref: "e1", role: "textbox", name: "Search", actions: ["type", "clear"] }),
    el({ ref: "e2", role: "button", name: "Search", actions: ["click"] }),
    el({ ref: "e3", role: "button", name: "Filter by price", actions: ["click"] }),
    el({ ref: "e4", role: "button", name: "Sort by date", actions: ["click"] }),
    el({ ref: "e5", role: "link", name: "Result one", ordinal: 1 }),
    el({ ref: "e6", role: "button", name: "Download", ordinal: 1 }),
    el({ ref: "e7", role: "link", name: "Result two", ordinal: 2 }),
    el({ ref: "e8", role: "link", name: "Result three", ordinal: 3 }),
    el({ ref: "e9", role: "navigation", name: "Home", actions: [] }),
    el({ ref: "e10", role: "link", name: "Sign in", actions: [] }),
    el({ ref: "e11", role: "button", name: "Accept cookies", actions: ["click"] }),
  ];
}

// --- grouping -----------------------------------------------------------

test("the group set is closed and named", () => {
  assert.deepEqual([...ACTION_GROUPS], [
    "search", "filters", "results", "media", "forms", "navigation", "actions", "other",
  ]);
});

test("a search field is `search`, not `forms`", () => {
  // It is also a textbox. Putting it in `forms` would bury it under the intent
  // that needs it most.
  assert.equal(groupOf(el({ role: "textbox", name: "Search" })), "search");
  assert.equal(groupOf(el({ role: "searchbox", name: "anything" })), "search");
  assert.equal(groupOf(el({ role: "textbox", name: "Email address" })), "forms");
});

test("a filter is `filters`, a primary button is `actions`", () => {
  assert.equal(groupOf(el({ name: "Filter by price" })), "filters");
  assert.equal(groupOf(el({ name: "Sort by date" })), "filters");
  assert.equal(groupOf(el({ name: "Continue" })), "actions");
});

test("a control inside a result entity is a RESULT, whatever its role", () => {
  // A "Download" button on a result card is a result control. Classifying it as a
  // primary action puts it in the same bucket as "Checkout" and loses it.
  assert.equal(groupOf(el({ name: "Download", ordinal: 1 })), "results");
  assert.equal(groupOf(el({ name: "Download", ordinal: 7 })), "results");
  assert.equal(groupOf(el({ name: "Download" })), "media");
});

test("media controls are grouped by role and by name", () => {
  assert.equal(groupOf(el({ role: "video", name: "", actions: [] })), "media");
  assert.equal(groupOf(el({ name: "Watch trailer" })), "media");
  assert.equal(groupOf(el({ name: "Download full size" })), "media");
});

test("landmarks and links are navigation", () => {
  assert.equal(groupOf(el({ role: "navigation", name: "Breadcrumb", actions: [] })), "navigation");
  assert.equal(groupOf(el({ role: "link", name: "Docs", actions: [] })), "navigation");
});

test("an unrecognised element lands in `other`, never nowhere", () => {
  // Rule 1: filtering may reorder attention but must never hide a control
  // because the grouper did not understand it.
  assert.equal(groupOf(el({ role: "application", name: "Canvas" })), "other");
});

// --- discovery ----------------------------------------------------------

test("discoverActions groups everything and accounts for all of it", () => {
  const discovered = discoverActions(searchPage());
  assert.equal(discovered.stats.total, 11);
  assert.equal(discovered.stats.grouped, 11, "an element was lost during grouping");
  assert.equal(discovered.stats.grouped + discovered.stats.ungrouped, discovered.stats.total);
  assert.ok(discovered.stats.byGroup.search >= 1);
  assert.ok(discovered.stats.byGroup.filters >= 2);
  assert.ok(discovered.stats.byGroup.results >= 3);
});

test("an element with no ref is not counted as actionable", () => {
  // It cannot be acted on, so counting it would inflate every number and corrupt
  // the cap arithmetic.
  const discovered = discoverActions([el({ ref: "" }), el({ ref: "e1" })]);
  assert.equal(discovered.stats.total, 1);
  assert.equal(discovered.stats.grouped, 1);
});

test("an invisible element is not offered as actionable", () => {
  const discovered = discoverActions([el({ ref: "e1", visible: false }), el({ ref: "e2" })]);
  assert.equal(discovered.stats.grouped, 1);
  assert.ok(!discovered.groups.actions.some((e) => e.ref === "e1"));
});

test("discoverActions tolerates junk", () => {
  for (const input of [null, undefined, [], [null], [{ }]]) {
    const discovered = discoverActions(/** @type {any} */ (input));
    assert.equal(discovered.stats.grouped, 0);
  }
});

// --- intent filtering ---------------------------------------------------

test("a search intent gets the field, the filters and the results", () => {
  const { groups } = selectForIntent(searchPage(), { intent: "search" });
  assert.ok(groups.search, "the search field was filtered away");
  assert.ok(groups.filters, "the filters were filtered away");
  assert.ok(groups.results, "the results were filtered away");
});

test("a search intent does NOT get the cookie banner", () => {
  const { groups } = selectForIntent(searchPage(), { intent: "search" });
  const refs = Object.values(groups).flat().map((e) => e.ref);
  assert.ok(!refs.includes("e11"), "the cookie banner crowded out the results");
  // Navigation IS included for a search intent, deliberately: a landmark is how
  // the model knows where it is, and two or three nav controls cost nothing next
  // to the 189 they replace.
  assert.ok(refs.includes("e9"), "the search intent lost the page's landmarks");
});

test("the ungrouped count is reported, so `other` is auditable", () => {
  const { stats } = selectForIntent([...searchPage(), el({ ref: "e99", role: "application", name: "Canvas" })], {
    intent: "search",
  });
  assert.equal(stats.ungrouped, 1, "an element the grouper did not understand was not reported");
});

test("every element is still reachable under SOME intent", () => {
  // Rule 1, tested end to end: no element may be invisible to every intent.
  const page = searchPage();
  const seen = new Set();
  for (const intent of ["generic", "search", "media_research", "auth", "navigation"]) {
    const { groups } = selectForIntent(page, { intent });
    for (const ref of Object.values(groups).flat().map((e) => e.ref)) seen.add(ref);
  }
  const missing = page.map((e) => e.ref).filter((ref) => !seen.has(ref));
  assert.deepEqual(missing, [], `unreachable under every intent: ${missing.join(", ")}`);
});

test("an unknown intent gets everything rather than nothing", () => {
  // A wrong intent string must not produce an empty page, which the model would
  // read as "there is nothing here".
  const { groups } = selectForIntent(searchPage(), { intent: "vibes" });
  const total = Object.values(groups).flat().length;
  assert.equal(total, 11, `an unknown intent hid ${11 - total} elements`);
});

test("a missing intent behaves as generic", () => {
  // Generic is the "show me the page" intent: actions, forms, navigation and
  // results, but NOT the search-specific and media-specific groups, which is what
  // keeps a default request from being a full inventory.
  const page = [...searchPage(), el({ ref: "g1", role: "textbox", name: "Email address" })];
  const { groups } = selectForIntent(page);
  assert.ok(groups.actions, "generic lost the primary actions");
  assert.ok(groups.forms, "generic lost the form controls");
  assert.ok(groups.navigation, "generic lost the navigation");
  assert.ok(!groups.media, "generic should not reach for the media vocabulary");
});

test("media_research surfaces media and not the search field", () => {
  const page = [...searchPage(), el({ ref: "m1", role: "video", name: "", actions: [] })];
  const { groups } = selectForIntent(page, { intent: "media_research" });
  assert.ok(groups.media, "no media group for a media intent");
  const refs = Object.values(groups).flat().map((e) => e.ref);
  assert.ok(!refs.includes("e1"), "the search field crowded out the media");
});

test("auth surfaces forms", () => {
  const page = [el({ ref: "a1", role: "textbox", name: "Email address" }), el({ ref: "a2", role: "button", name: "Continue" })];
  const { groups } = selectForIntent(page, { intent: "auth" });
  assert.ok(groups.forms);
  assert.ok(groups.actions);
});

// --- capping ------------------------------------------------------------

test("a group over the cap is truncated and the drop is REPORTED", () => {
  // Truncation that is not reported is how a model concludes a page has 24
  // filters when it has 90.
  const page = Array.from({ length: 90 }, (_, i) => el({ ref: `f${i}`, name: `Filter ${i}` }));
  const { groups, dropped, truncated } = capPerGroup({ filters: page }, DEFAULT_GROUP_CAP);
  assert.equal(groups.filters.length, DEFAULT_GROUP_CAP);
  assert.equal(dropped.filters, 66);
  assert.equal(truncated, true);
});

test("a group under the cap is untouched and reports no drop", () => {
  const { groups, dropped, truncated } = capPerGroup({ filters: [el({ ref: "a" })] }, 24);
  assert.equal(groups.filters.length, 1);
  assert.deepEqual(dropped, {});
  assert.equal(truncated, false);
});

test("the cap is applied per group, not to the total", () => {
  // A global cap would let one group starve the others, which is the exact
  // failure intent filtering exists to prevent.
  const page = [
    ...Array.from({ length: 50 }, (_, i) => el({ ref: `f${i}`, name: `Filter ${i}` })),
    ...Array.from({ length: 50 }, (_, i) => el({ ref: `r${i}`, name: `Result ${i}`, ordinal: i })),
  ];
  const { groups } = selectForIntent(page, { intent: "search", cap: 10 });
  assert.equal(groups.filters.length, 10);
  assert.equal(groups.results.length, 10);
});

test("capping tolerates junk", () => {
  for (const input of [null, undefined, {}]) {
    const result = capPerGroup(/** @type {any} */ (input), 10);
    assert.equal(result.truncated, false);
  }
});

// --- the token win ------------------------------------------------------

test("a search intent sends a small fraction of a 200-element page", () => {
  // The number C22 exists to move. 200 flat elements is the defect; a search
  // intent on the same page should be a small, targeted set.
  const page = [
    ...searchPage(),
    ...Array.from({ length: 189 }, (_, i) =>
      el({ ref: `n${i}`, role: "link", name: `Nav link ${i}`, actions: [] }),
    ),
  ];
  assert.equal(page.length, 200);

  const flat = discoverActions(page);
  const filtered = selectForIntent(page, { intent: "search" });
  const sent = Object.values(filtered.groups).flat().length;

  assert.equal(flat.stats.total, 200, "the flat baseline is not the 200-element page");
  assert.ok(sent < 40, `a search intent still sent ${sent} of 200 elements`);
  // ...and the eight that matter are all still in it.
  const refs = new Set(Object.values(filtered.groups).flat().map((e) => e.ref));
  for (const ref of ["e1", "e2", "e3", "e4", "e5", "e6", "e7", "e8"]) {
    assert.ok(refs.has(ref), `the search intent dropped ${ref}`);
  }
});

// --- the summary --------------------------------------------------------

test("the summary is counts and names, never a re-dump", () => {
  const { groups } = selectForIntent(searchPage(), { intent: "search" });
  const summary = summarizeActions(groups);
  assert.match(summary, /search \(/);
  assert.match(summary, /4 results \(/, summary);
  // The four results are two links and the Download button on the first card.
  assert.match(summary, /"Download"/, summary);
  assert.ok(summary.length < 400, `the summary is ${summary.length} characters - that is a re-dump`);
});

test("the summary bounds the names it lists per group", () => {
  const page = Array.from({ length: 90 }, (_, i) => el({ ref: `r${i}`, name: `Result ${i}`, ordinal: i }));
  const { groups } = selectForIntent(page, { intent: "search", cap: 90 });
  const summary = summarizeActions(groups, { limit: 3 });
  assert.match(summary, /\+87 more/);
});

test("an empty page summarises honestly", () => {
  assert.equal(summarizeActions({}), "no actionable elements were found");
  assert.equal(summarizeActions(/** @type {any} */ (null)), "no actionable elements were found");
});
