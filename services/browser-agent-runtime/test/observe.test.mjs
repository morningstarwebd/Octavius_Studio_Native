// Characterisation tests for the CURRENT worker behaviour.
//
// These exist so Phase 2's perception rewrite is provably intentional: they pin
// today's observable behaviour of `observe.mjs`, and Phase 2 changes it on
// purpose. If one of these fails after a perception change, the change was not
// reviewed — not "the test needs updating".
//
// Source under test: `src/observe.mjs`

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import {
  MAX_ELEMENTS,
  MAX_NAME_CHARS,
  MAX_TEXT_CHARS,
  SCRAPER_SOURCE,
  TRUST_TAG,
  buildObservation,
  detectAuthState,
  sanitizeElementId,
} from "../src/observe.mjs";

/**
 * A minimal-but-realistic observation input, matching what `adapter.observe()`
 * actually passes today.
 * @param {Partial<import("../src/observe.mjs").ObservationInput>} [overrides]
 * @returns {import("../src/observe.mjs").ObservationInput}
 */
function input(overrides = {}) {
  return {
    session: { sessionId: "s-1", surfaceId: "f-1", profileId: "octavius-browser", downloadPath: "D:/x" },
    tab: { id: "t1", owner: "agent" },
    page: { id: "page-0", owner: "agent" },
    url: "https://example.com/",
    origin: "https://example.com",
    title: "Example",
    loading: false,
    lifecycle: "ready",
    authState: "unknown",
    elements: [
      { id: "e0", role: "button", name: "Go", enabled: true, visible: true },
      { id: "e1", role: "a", name: "Docs", enabled: true, visible: true },
    ],
    text: "Example Domain",
    prev: null,
    ...overrides,
  };
}

test("budget constants are pinned", () => {
  assert.equal(MAX_ELEMENTS, 160);
  assert.equal(MAX_TEXT_CHARS, 6000);
  assert.equal(MAX_NAME_CHARS, 160);
});

test("TRUST_TAG is the single untrusted-web-content literal (D5)", () => {
  assert.equal(TRUST_TAG, "untrusted-web-content");
});

// --- buildObservation ------------------------------------------------------

test("buildObservation on a first observation reports everything as added", () => {
  const obs = buildObservation(input());
  assert.deepEqual(obs.delta.added, ["e0", "e1"]);
  assert.deepEqual(obs.delta.removed, []);
  assert.equal(obs.delta.textChanged, true);
  assert.equal(obs.changed_since_previous_state, true);
  assert.equal(obs.trust, "untrusted-web-content");
});

test("buildObservation carries the snake_case wire shape Rust parses", () => {
  const obs = buildObservation(
    input({ tab: { id: "t7", owner: "user" }, page: { id: "page-42", owner: "user" } }),
  );
  assert.equal(obs.session_id, "s-1");
  assert.equal(obs.surface_id, "f-1");
  assert.equal(obs.page_state_id, "page-42");
  assert.equal(obs.active_tab_id, "t7");
  assert.equal(obs.owner, "user");
  assert.equal(obs.url, "https://example.com/");
  assert.equal(obs.origin, "https://example.com");
  assert.equal(obs.title, "Example");
  assert.equal(obs.loading, false);
  assert.equal(obs.lifecycle, "ready");
  assert.equal(obs.auth_state, "unknown");
  assert.equal(obs.relevant_text, "Example Domain");
});

test("buildObservation delta math is set-based, not positional", () => {
  const prev = buildObservation(input());
  // Same two ids, different order plus one new id inserted at the top.
  const next = buildObservation(
    input({
      elements: [
        { id: "e9", role: "link", name: "New", enabled: true, visible: true },
        { id: "e1", role: "a", name: "Docs", enabled: true, visible: true },
        { id: "e0", role: "button", name: "Go", enabled: true, visible: true },
      ],
      prev,
    }),
  );
  assert.deepEqual(next.delta.added, ["e9"]);
  assert.deepEqual(next.delta.removed, []);
});

test("buildObservation reports removals", () => {
  const prev = buildObservation(input());
  const next = buildObservation(input({ elements: [], prev }));
  assert.deepEqual(next.delta.added, []);
  assert.deepEqual(next.delta.removed, ["e0", "e1"]);
  assert.equal(next.changed_since_previous_state, true);
});

test("buildObservation reports textChanged when only text moves", () => {
  const prev = buildObservation(input());
  const next = buildObservation(input({ text: "Example Domain This Domain", prev }));
  assert.deepEqual(next.delta.added, []);
  assert.deepEqual(next.delta.removed, []);
  assert.equal(next.delta.textChanged, true);
});

test("buildObservation is unchanged when nothing moved", () => {
  const prev = buildObservation(input());
  const next = buildObservation(input({ prev }));
  assert.deepEqual(next.delta, { added: [], removed: [], textChanged: false });
  assert.equal(next.changed_since_previous_state, false);
});

test("buildObservation tolerates a prev with no elements (D3 robustness)", () => {
  const next = buildObservation(input({ prev: /** @type {any} */ ({}) }));
  assert.deepEqual(next.delta.added, ["e0", "e1"]);
  assert.deepEqual(next.delta.removed, []);
});

// --- sanitizeElementId — the injection guard --------------------------------

test("sanitizeElementId strips anything outside [A-Za-z0-9_-]", () => {
  assert.equal(sanitizeElementId("e17"), "e17");
  assert.equal(sanitizeElementId("e-17_a"), "e-17_a");
  assert.equal(sanitizeElementId("e1;alert(1)"), "e1alert1");
  assert.equal(sanitizeElementId("e1\"><script>"), "e1script");
  assert.equal(sanitizeElementId("a b\tc"), "abc");
});

test("sanitizeElementId closes the Runtime.evaluate injection vector", () => {
  // The ref is interpolated into `[data-octavius-ref="${clean}"]`. Anything that
  // can escape that string must be gone.
  for (const payload of [
    'e1" or "1"="1',
    'e1",alert(1),n.querySelector("',
    "e1'],(function(){/*",
    "e1\\",
  ]) {
    const clean = sanitizeElementId(payload);
    assert.ok(!clean.includes('"'), `quote survived: ${payload}`);
    assert.ok(!clean.includes("'"), `apostrophe survived: ${payload}`);
    assert.ok(!clean.includes("\\"), `backslash survived: ${payload}`);
    assert.match(clean, /^[A-Za-z0-9_-]*$/);
  }
});

test("sanitizeElementId coerces null/undefined to empty string", () => {
  assert.equal(sanitizeElementId(null), "");
  assert.equal(sanitizeElementId(undefined), "");
  assert.equal(sanitizeElementId(/** @type {any} */ ({})), "[objectObject]".replace(/[^A-Za-z0-9_-]/g, ""));
});

// --- detectAuthState — reachable set is only two values today (D12) -----------

test("detectAuthState reachable set is exactly {required, unknown} today", () => {
  const seen = new Set();
  for (const hasPasswordField of [true, false]) {
    for (const url of ["", "https://example.com/login", "https://example.com/"]) {
      seen.add(detectAuthState({ hasPasswordField, url }));
    }
  }
  assert.deepEqual([...seen].sort(), ["required", "unknown"]);
});

test("detectAuthState ignores url entirely today", () => {
  assert.equal(detectAuthState({ hasPasswordField: false, url: "https://x/login" }), "unknown");
  assert.equal(detectAuthState({ hasPasswordField: true, url: "" }), "required");
});

// --- SCRAPER_SOURCE — pinned until Phase 2 removes the ref-writing loop -----

test("SCRAPER_SOURCE interpolates the budget constants", () => {
  assert.ok(SCRAPER_SOURCE.includes(String(MAX_ELEMENTS)));
  assert.ok(SCRAPER_SOURCE.includes(String(MAX_TEXT_CHARS)));
  assert.ok(SCRAPER_SOURCE.includes(String(MAX_NAME_CHARS)));
});

test("SCRAPER_SOURCE selects the eight interactive selectors", () => {
  for (const selector of [
    "a",
    "button",
    "input",
    "textarea",
    "select",
    '[role="button"]',
    '[role="link"]',
    '[role="textbox"]',
  ]) {
    assert.ok(SCRAPER_SOURCE.includes(selector), `missing selector: ${selector}`);
  }
});

test("SCRAPER_SOURCE never returns a value for a credential field", () => {
  // The credential branch must clear `value` in the emitted object.
  assert.ok(
    SCRAPER_SOURCE.includes("value: credential ? undefined"),
    "credential value suppression regressed",
  );
});

test("SCRAPER_SOURCE no longer writes data-octavius-ref — D3 is fixed", () => {
  // Was pinned as a *present* defect so the removal would fail loudly. Phase 2
  // has now removed it: perception must never mutate the page it observes, or the
  // agent's view of the page can differ from the human's.
  assert.ok(
    !SCRAPER_SOURCE.includes("setAttribute("),
    `perception must not write to the page, found: ${SCRAPER_SOURCE.match(/setAttribute\([^\n]*/)?.[0]}`,
  );
  // The attribute is still *read*, for the legacy selector path Phase 3 deletes.
  assert.ok(SCRAPER_SOURCE.includes("getAttribute('data-octavius-ref')"));
});

test("no perception module writes to the page", () => {
  // The same rule, checked across every Phase 2 module rather than one string.
  //
  // Comments and string literals are stripped first. Several modules *name* the
  // forbidden calls in prose explaining why they do not make them, and a naive
  // substring scan flags the documentation as if it were the bug.
  const FORBIDDEN = [
    /\.setAttribute\s*\(/,
    /\.insertBefore\s*\(/,
    /\.appendChild\s*\(/,
    /\.innerHTML\s*=/,
    /\.click\s*\(\s*\)/,
    /\.remove\s*\(\s*\)/,
    /document\.write\s*\(/,
    /new\s+MutationObserver/,
  ];

  for (const name of [
    "ax.mjs",
    "dom.mjs",
    "geometry.mjs",
    "normalize.mjs",
    "classify.mjs",
    "entities.mjs",
    "diff.mjs",
    "auth.mjs",
    "page-model.mjs",
    "refs.mjs",
    "index.mjs",
  ]) {
    const raw = readFileSync(new URL(`../src/perception/${name}`, import.meta.url), "utf8");
    const code = raw
      .replace(/\/\*[\s\S]*?\*\//g, " ")
      .replace(/(^|[^:])\/\/.*$/gm, "$1")
      .replace(/(['"`])(?:\\.|(?!\1)[^\\\n])*\1/g, '""');

    for (const pattern of FORBIDDEN) {
      assert.ok(
        !pattern.test(code),
        `${name} mutates the page: matched ${pattern}`,
      );
    }
  }
});
