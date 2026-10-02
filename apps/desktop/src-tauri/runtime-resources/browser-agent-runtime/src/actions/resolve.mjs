// `actions/resolve.mjs` - the three-tier staleness ladder (C17, §5.2).
//
// The protocol's promise is that a ref the model holds either still means what
// it meant, or the agent says so precisely. There is no third outcome where the
// adapter guesses.
//
//   tier 1  pageStateId mismatch            -> STALE_PAGE, never retried
//   tier 2  DOM.describeNode says alive     -> act
//   tier 3  node is dead                    -> re-perceive L2, match by
//                                              fingerprint, then
//                                              STALE_NODE_RECOVERED and act
//   tier 4  no match                        -> ELEMENT_NOT_FOUND + the three
//                                              nearest candidates by (role, name)
//
// Tier 1 is deliberately terminal. A different page state means a different
// document: the fingerprint that identified a "Search" button on the old page
// would just as happily match a "Search" button on an unrelated page, and
// clicking that is the worst outcome available.
//
// Recovery happens **exactly once** per action (`MAX_RETRIES_PER_ACTION = 1`).
// A page that re-renders under us usually settles on the second look; one that
// does not is a page that will not cooperate, and retrying forever turns a
// clear error into a hang.

import { fingerprintOf } from "../perception/refs.mjs";

/** §0.B.2: one recovery attempt per action, never a loop. */
export const MAX_RETRIES_PER_ACTION = 1;

/** How similar a candidate must be to be worth showing the model. */
const CANDIDATE_MIN_SCORE = 0.34;

/** @typedef {import("../perception/refs.mjs").RefRecord} RefRecord */

/**
 * The subset of a `RefRecord` this module actually reads.
 *
 * Narrower than `RefRecord` on purpose: the resolver needs an identity and a
 * fingerprint, and nothing else. Typing the parameter as the full record would
 * force every caller — and every test — to fabricate fields this function never
 * looks at.
 *
 * @typedef {object} RefLike
 * @property {string} ref
 * @property {number} backendNodeId
 * @property {string} fingerprint
 * @property {string} [role]
 * @property {string} [name]
 */

/**
 * @typedef {object} ResolveContext
 * @property {(backendNodeId: number) => Promise<boolean>} isAlive
 * @property {(fingerprint: string) => Promise<any>} [rePerceive]
 *   Called with a fingerprint to re-acquire after a re-render, and with the
 *   sentinel `"__all__"` to list the page's current elements for the
 *   nearest-candidate report.
 */

/**
 * @typedef {object} Resolved
 * @property {true} ok
 * @property {number} backendNodeId
 * @property {string} ref
 * @property {"live" | "recovered"} status
 * @property {number} [previousBackendNodeId] set when recovered
 */

/** @typedef {"STALE_PAGE" | "STALE_ELEMENT" | "ELEMENT_NOT_FOUND" | "TAB_MISMATCH"} FailureCode */

/**
 * @typedef {object} ResolveFailure
 * @property {false} ok
 * @property {FailureCode} code
 * @property {string} message a directive, per the D2 recovery convention
 * @property {{ref: string, role: string, name: string, score: number}[]} [candidates]
 */

/** @typedef {Resolved | ResolveFailure} ResolveResult */

/**
 * @param {FailureCode} code
 * @param {string} message
 * @returns {ResolveFailure}
 */
function fail(code, message) {
  return { ok: false, code, message };
}

/**
 * Score how much a candidate element resembles what the model asked for.
 *
 * Role must match exactly. Name is compared on normalised tokens, so "Download
 * report (PDF)" still matches "Download report" but "Delete file" does not.
 * Weighted toward the name, because two buttons on a page are far more often
 * told apart by their label than by their role.
 *
 * @param {{role?: string, name?: string | null}} want
 * @param {{role?: string, name?: string | null}} have
 * @returns {number} 0..1
 */
export function similarity(want, have) {
  if (String(want?.role ?? "") !== String(have?.role ?? "")) return 0;
  const wantTokens = tokenize(want?.name);
  const haveTokens = tokenize(have?.name);
  if (!wantTokens.length && !haveTokens.length) return 0.5;
  if (!wantTokens.length || !haveTokens.length) return 0.25;
  const haveSet = new Set(haveTokens);
  const shared = wantTokens.filter((t) => haveSet.has(t)).length;
  if (!shared) return 0;
  // Jaccard, so a candidate that matches everything but is enormously verbose
  // does not score a perfect 1.0.
  const union = new Set([...wantTokens, ...haveTokens]).size;
  return shared / union;
}

/**
 * @param {string | null | undefined} name
 * @returns {string[]}
 */
function tokenize(name) {
  return String(name ?? "")
    .toLowerCase()
    .split(/[^a-z0-9]+/i)
    .filter((t) => t.length > 0);
}

/**
 * The three nearest elements, so the model is told what IS there instead of
 * being told only that its ref is gone. A bare `ELEMENT_NOT_FOUND` on a page
 * with forty buttons costs a whole extra perceive.
 *
 * @param {{role?: string, name?: string | null}} want
 * @param {any[]} elements
 * @returns {{ref: string, role: string, name: string, score: number}[]}
 */
export function nearestCandidates(want, elements) {
  return (elements ?? [])
    .map((element) => ({
      ref: String(element?.ref ?? ""),
      role: String(element?.role ?? ""),
      name: String(element?.name ?? ""),
      score: similarity(want, element),
    }))
    .filter((candidate) => candidate.ref && candidate.score >= CANDIDATE_MIN_SCORE)
    .sort((a, b) => b.score - a.score)
    .slice(0, 3);
}

/**
 * Resolve one ref to a live backend node id, or fail with a precise reason.
 *
 * @param {object} input
 * @param {string} [input.ref] the model-facing ref
 * @param {string} [input.pageStateId] the page state the ref was minted in
 * @param {string} [input.currentPageStateId] the tab's current epoch
 * @param {string} [input.tabId] the tab the ref belongs to
 * @param {string} [input.currentTabId] the tab the action targets
 * @param {{role?: string, name?: string | null}} [input.hint] what the model believed it was clicking
 * @param {RefLike | undefined} [input.record] the registry record for `ref`
 * @param {ResolveContext} input.ctx
 * @param {boolean} [input.allowRecovery]
 * @returns {Promise<ResolveResult>}
 */
export async function resolveRef({
  ref,
  pageStateId,
  currentPageStateId,
  tabId,
  currentTabId,
  hint,
  record,
  ctx,
  allowRecovery = true,
}) {
  // --- tier 1: is this ref even from the current page? ------------------
  if (pageStateId && currentPageStateId && pageStateId !== currentPageStateId) {
    return fail(
      "STALE_PAGE",
      `The page changed since this ref was issued (${pageStateId} -> ${currentPageStateId}). Perceive again and use a fresh ref.`,
    );
  }
  if (tabId && currentTabId && tabId !== currentTabId) {
    return fail(
      "TAB_MISMATCH",
      `That ref belongs to tab ${tabId}, not ${currentTabId}. Perceive the target tab again.`,
    );
  }

  // --- the fingerprint to re-acquire by --------------------------------
  // Taken from the registry record when we have one, because that is the value
  // minted alongside the ref. The model's own `hint` is only a fallback, and is
  // untrusted: it is the model's belief about the page, not a fact about it.
  const fingerprint = record?.fingerprint ?? (hint ? fingerprintOf(/** @type {any} */ (hint)) : "");
  const want = { role: record?.role ?? hint?.role, name: record?.name ?? hint?.name };

  /** @param {number} backendNodeId @param {string} [note] */
  const stale = (backendNodeId, note) =>
    fail(
      "STALE_ELEMENT",
      `The element behind that ref is gone (node ${backendNodeId} no longer exists)${note ? ` - ${note}` : ""}. Perceive again.`,
    );

  // --- tier 2: the node we recorded is still alive ----------------------
  if (record && Number.isFinite(record.backendNodeId)) {
    if (await ctx.isAlive(record.backendNodeId)) {
      return {
        ok: true,
        backendNodeId: record.backendNodeId,
        ref: record.ref,
        status: "live",
      };
    }
    if (!allowRecovery) return stale(record.backendNodeId, "recovery already used for this action");
  }

  // --- tier 3: recover by fingerprint ----------------------------------
  // A React re-render replaces the DOM node but keeps the element the model was
  // looking at. The fingerprint is what survives.
  if (allowRecovery && fingerprint) {
    const rePerceive = ctx.rePerceive;
    const found = rePerceive ? await rePerceive(fingerprint) : null;
    const match = Array.isArray(found) ? found[0] : found;
    if (match && Number.isFinite(Number(match.backendNodeId))) {
      const recoveredId = Number(match.backendNodeId);
      // Trust but verify: a fingerprint match is a hypothesis, and clicking a
      // hypothesis is exactly the failure this whole ladder exists to prevent.
      if (await ctx.isAlive(recoveredId)) {
        return {
          ok: true,
          backendNodeId: recoveredId,
          ref: String(match.ref ?? record?.ref ?? ref ?? ""),
          status: "recovered",
          previousBackendNodeId: record?.backendNodeId,
        };
      }
    }
  }

  // --- tier 4: gone, and we cannot prove what replaced it --------------
  if (record) return stale(record.backendNodeId, "no element on the page matched it");
  if (!ref) {
    return fail("ELEMENT_NOT_FOUND", "No ref was supplied, so there is nothing to act on.");
  }

  const elements = ctx.rePerceive ? (await ctx.rePerceive("__all__"))?.interactive ?? [] : [];
  const candidates = nearestCandidates(want, elements);
  const suffix = candidates.length
    ? ` Closest on the page: ${candidates.map((c) => `${c.role} "${c.name}" (${c.ref})`).join("; ")}.`
    : "";
  return {
    ok: false,
    code: "ELEMENT_NOT_FOUND",
    message: `No element on the page matches that ref.${suffix} Perceive again.`,
    candidates,
  };
}
