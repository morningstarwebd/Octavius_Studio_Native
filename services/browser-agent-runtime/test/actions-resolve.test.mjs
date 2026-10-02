// C17 - `actions/resolve.mjs`: the three-tier staleness ladder.
//
// The defect this file exists to kill: a ref silently resolving to whatever now
// occupies its slot, or to a same-named control on a different page. Both look
// like success to the caller and are the worst outcomes the adapter has.

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  MAX_RETRIES_PER_ACTION,
  nearestCandidates,
  resolveRef,
  similarity,
} from "../src/actions/resolve.mjs";

/**
 * A resolve context over a mutable set of live nodes.
 * @param {{live?: number[], byFingerprint?: Record<string, any>, all?: any[]}} state
 */
function ctxFor(state) {
  return {
    /** @param {number} id */
    isAlive: async (id) => (state.live ?? []).includes(id),
    /** @param {string} fingerprint */
    rePerceive: async (fingerprint) =>
      fingerprint === "__all__"
        ? { interactive: state.all ?? [] }
        : (state.byFingerprint ?? {})[fingerprint],
  };
}

const RECORD = {
  ref: "e7",
  backendNodeId: 42,
  fingerprint: "button|download report",
  role: "button",
  name: "Download report",
};

// --- tier 1: terminal, never retried ------------------------------------

test("a page-state mismatch is STALE_PAGE and is never recovered", async () => {
  let recoveryAttempts = 0;
  const result = await resolveRef({
    ref: "e7",
    pageStateId: "page-3",
    currentPageStateId: "page-4",
    record: RECORD,
    ctx: {
      isAlive: async () => true,
      rePerceive: async () => {
        recoveryAttempts += 1;
        return { backendNodeId: 99, ref: "e7" };
      },
    },
  });
  assert.equal(result.ok, false);
  assert.equal(result.code, "STALE_PAGE");
  assert.equal(recoveryAttempts, 0, "a different document must not be fingerprint-matched");
});

test("the STALE_PAGE message is a directive, not a diagnostic", async () => {
  const result = await resolveRef({
    pageStateId: "page-3",
    currentPageStateId: "page-4",
    record: RECORD,
    ctx: ctxFor({ live: [42] }),
  });
  assert.equal(result.ok, false);
  assert.match(/** @type {any} */ (result).message, /Perceive again/);
});

test("a ref from another tab is refused", async () => {
  const result = await resolveRef({
    tabId: "t1",
    currentTabId: "t2",
    record: RECORD,
    ctx: ctxFor({ live: [42] }),
  });
  assert.equal(result.ok, false);
  assert.equal(/** @type {any} */ (result).code, "TAB_MISMATCH");
});

// --- tier 2: still alive ------------------------------------------------

test("a live node resolves with no CDP work beyond the liveness check", async () => {
  const result = await resolveRef({
    ref: "e7",
    record: RECORD,
    ctx: ctxFor({ live: [42] }),
  });
  assert.equal(result.ok, true);
  assert.equal(/** @type {any} */ (result).backendNodeId, 42);
  assert.equal(/** @type {any} */ (result).status, "live");
});

test("no ref and no record is ELEMENT_NOT_FOUND, not a crash", async () => {
  const result = await resolveRef({ ctx: ctxFor({ live: [] }) });
  assert.equal(result.ok, false);
  assert.equal(/** @type {any} */ (result).code, "ELEMENT_NOT_FOUND");
});

// --- tier 3: recover by fingerprint -------------------------------------

test("a dead node is recovered by fingerprint after a React re-render", async () => {
  const result = await resolveRef({
    ref: "e7",
    record: RECORD,
    ctx: ctxFor({
      live: [77], // the old node 42 is gone; 77 is the re-render's replacement
      byFingerprint: { "button|download report": { backendNodeId: 77, ref: "e7" } },
    }),
  });
  assert.equal(result.ok, true);
  assert.equal(/** @type {any} */ (result).backendNodeId, 77);
  assert.equal(/** @type {any} */ (result).status, "recovered");
  assert.equal(/** @type {any} */ (result).previousBackendNodeId, 42);
});

test("a fingerprint match that is itself dead is NOT trusted", async () => {
  // The fingerprint identified something, but that something is gone too. Trusting
  // it would produce a click at coordinates belonging to nothing.
  const result = await resolveRef({
    ref: "e7",
    record: RECORD,
    ctx: ctxFor({
      live: [],
      byFingerprint: { "button|download report": { backendNodeId: 77, ref: "e7" } },
    }),
  });
  assert.equal(result.ok, false);
  assert.equal(/** @type {any} */ (result).code, "STALE_ELEMENT");
});

test("recovery happens exactly once per action", async () => {
  assert.equal(MAX_RETRIES_PER_ACTION, 1);
  let attempts = 0;
  const result = await resolveRef({
    ref: "e7",
    record: RECORD,
    allowRecovery: false,
    ctx: {
      isAlive: async () => false,
      rePerceive: async () => {
        attempts += 1;
        return { backendNodeId: 77, ref: "e7" };
      },
    },
  });
  assert.equal(result.ok, false);
  assert.equal(attempts, 0, "recovery ran even though it was already spent");
});

test("a page that re-renders forever is a clear error, not a hang", async () => {
  // Simulate the action loop: retry until MAX_RETRIES is spent, then stop.
  let rePerceives = 0;
  const ctx = {
    isAlive: async () => false,
    rePerceive: async () => {
      rePerceives += 1;
      return { backendNodeId: 500 + rePerceives, ref: "e7" };
    },
  };
  const results = [];
  for (let attempt = 0; attempt < 5; attempt += 1) {
    const result = await resolveRef({
      ref: "e7",
      record: RECORD,
      allowRecovery: attempt < MAX_RETRIES_PER_ACTION,
      ctx,
    });
    results.push(result);
    if (!result.ok) break;
  }
  assert.equal(results[results.length - 1].ok, false, "the loop never terminated in an error");
  assert.ok(rePerceives <= MAX_RETRIES_PER_ACTION, `re-perceived ${rePerceives} times`);
});

// --- tier 4: gone, and say what IS there -------------------------------

test("ELEMENT_NOT_FOUND names the three nearest controls", async () => {
  const result = await resolveRef({
    ref: "e7",
    hint: { role: "button", name: "Download report" },
    ctx: ctxFor({
      live: [],
      all: [
        { ref: "e1", role: "button", name: "Download report" },
        { ref: "e2", role: "button", name: "Download invoice" },
        { ref: "e3", role: "link", name: "Download report" },
        { ref: "e4", role: "button", name: "Delete everything" },
      ],
    }),
  });
  assert.equal(result.ok, false);
  assert.equal(/** @type {any} */ (result).code, "ELEMENT_NOT_FOUND");
  const candidates = /** @type {any} */ (result).candidates;
  assert.ok(candidates.length > 0, "the model was told nothing about what is on the page");
  assert.ok(candidates.length <= 3);
  // A link is not a near miss for a button, however similar its name.
  assert.ok(!candidates.some((/** @type {any} */ c) => c.role === "link"));
  assert.equal(candidates[0].ref, "e1", "the exact match must rank first");
});

test("candidates are empty, not absent, when nothing resembles the ref", async () => {
  const result = await resolveRef({
    ref: "e7",
    hint: { role: "button", name: "Download report" },
    ctx: ctxFor({ live: [], all: [{ ref: "e1", role: "textbox", name: "Email" }] }),
  });
  assert.deepEqual(/** @type {any} */ (result).candidates, []);
  assert.match(/** @type {any} */ (result).message, /Perceive again/);
});

// --- similarity ---------------------------------------------------------

test("similarity requires an exact role match", () => {
  assert.equal(similarity({ role: "button", name: "Save" }, { role: "link", name: "Save" }), 0);
});

test("similarity tolerates extra words in the candidate", () => {
  const score = similarity({ role: "button", name: "Download" }, { role: "button", name: "Download report (PDF)" });
  assert.ok(score > 0 && score < 1, `expected a partial score, got ${score}`);
});

test("similarity is stable under case and punctuation", () => {
  const a = similarity({ role: "button", name: "Download Report" }, { role: "button", name: "download  report!" });
  assert.equal(a, 1);
});

test("an empty name is weakly similar, never confidently wrong", () => {
  assert.ok(similarity({ role: "button", name: "" }, { role: "button", name: "" }) <= 0.5);
  assert.equal(similarity({ role: "button", name: "Save" }, { role: "button", name: "" }), 0.25);
});

test("nearestCandidates is sorted and bounded", () => {
  const ranked = nearestCandidates({ role: "button", name: "Save" }, [
    { ref: "e1", role: "button", name: "Save" },
    { ref: "e2", role: "button", name: "Save as" },
    { ref: "e3", role: "button", name: "Save all" },
    { ref: "e4", role: "button", name: "Save draft" },
  ]);
  assert.equal(ranked.length, 3);
  assert.equal(ranked[0].ref, "e1");
  for (let i = 1; i < ranked.length; i += 1) {
    assert.ok(ranked[i - 1].score >= ranked[i].score, "candidates must be ranked");
  }
});

// --- the model is never handed a guess ----------------------------------

test("a resolved result is always a node that was verified alive", async () => {
  const checked = [];
  for (const live of [[42], [], [77]]) {
    const result = await resolveRef({
      ref: "e7",
      record: RECORD,
      ctx: ctxFor({ live, byFingerprint: { "button|download report": { backendNodeId: 77, ref: "e7" } } }),
    });
    if (result.ok) {
      checked.push(/** @type {any} */ (result).backendNodeId);
      assert.ok(live.includes(/** @type {any} */ (result).backendNodeId), "resolved a node that was not alive");
    }
  }
  assert.deepEqual(checked, [42, 77]);
});
