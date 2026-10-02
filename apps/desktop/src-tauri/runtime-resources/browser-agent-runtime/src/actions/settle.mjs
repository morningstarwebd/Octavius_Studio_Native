// `actions/settle.mjs` - deterministic settling (C19).
//
// The wrong way to do this is `await sleep(1000)`. It is either too short (the
// agent reads a half-rendered list and concludes the page has three results) or
// too long (every action costs a second, so a forty-step task costs a minute of
// sleeping). Both failure modes look identical from the outside: the agent
// either acts too early or wastes time.
//
// So settling is a *conjunction of observable conditions*, polled, with a
// deadline:
//
//   1. readyState is 'complete'          - the document finished parsing
//   2. network idle with a DECAY WINDOW  - no request for N ms, not "zero
//      requests", because a polling page never reaches zero
//   3. no visible spinner or progressbar  - via the AX tree, not the DOM, so a
//      styled div with class="spinner" is correctly ignored
//   4. the AX fingerprint is stable across two samples 200 ms apart
//
// Condition 4 is the one that actually matters and the reason this is not a
// sleep: a page can be `complete`, network-idle, and spinner-free while its
// content is still streaming in via a framework. What the agent cares about is
// whether *the thing it is about to read has stopped changing*, and only a
// structural sample can tell it that.
//
// A timeout is a legitimate outcome, not a failure: `{settled: false}` with the
// reason is more useful than throwing, because the caller can still act and
// report honestly.

import { fingerprintOf } from "../perception/refs.mjs";

/** C19 defaults. */
export const DEFAULT_TIMEOUT_MS = 10_000;

/** §5.4: the two AX samples must be this far apart to be independent. */
export const SAMPLE_INTERVAL_MS = 200;

/** Poll cadence. Fast enough to be responsive, slow enough not to spin. */
export const POLL_INTERVAL_MS = 50;

/**
 * How long the network must be quiet before a page counts as idle.
 *
 * A window rather than "zero in-flight requests": analytics beacons, polling
 * feeds and websocket heartbeats mean a genuinely finished page frequently still
 * has requests open. A zero-request condition would time out on almost every
 * real site.
 */
export const NETWORK_IDLE_DECAY_MS = 500;

/** AX roles that mean "still working". */
const BUSY_ROLES = new Set(["progressbar", "ProgressIndicator", "statusbar"]);

/** Accessible names that mean "still working", for sites that use a bare `status`. */
const BUSY_NAMES = /(?:^|\b)(loading|please wait|fetching|working|processing)\b/i;

/**
 * @typedef {object} SettleContext
 * @property {() => Promise<{readyState: string}>} readReadyState
 * @property {() => Promise<number>} inFlightRequests
 * @property {() => Promise<any[]>} sampleStructure returns the elements a fingerprint is taken over
 * @property {(ms: number) => Promise<void>} sleep
 * @property {() => number} [now] injectable clock, so a "never settles" test is
 *   two milliseconds instead of ten seconds of real time
 */

/**
 * @typedef {object} SettleResult
 * @property {boolean} settled
 * @property {number} waitedMs
 * @property {string} reason which condition was still unmet, or "settled"
 * @property {{readyState: string, inFlight: number, quietMs: number, spinner: boolean, fingerprint: string | null, samples: number}} evidence
 */

/**
 * A structural fingerprint of the page's interactive surface.
 *
 * Order-independent on purpose: a list that re-sorts itself is changing, but a
 * node whose `id` moved within the tree is not, and reporting the latter as
 * instability would prevent every page with a re-ordering animation from ever
 * settling.
 *
 * @param {any[]} elements
 * @returns {string}
 */
export function structuralFingerprint(elements) {
  const parts = (elements ?? [])
    .map((element) => `${fingerprintOf(element)}@${Math.round(Number(element?.bounds?.x ?? 0))},${Math.round(Number(element?.bounds?.y ?? 0))}`)
    .sort();
  return `${parts.length}:${parts.join("|")}`;
}

/**
 * Is anything on the page visibly still working?
 *
 * Read from the AX tree rather than the DOM: a `div class="spinner"` that has
 * been replaced by a CSS animation the page forgot to remove is not busy, and a
 * `<div role="progressbar">` that is genuinely measuring something is. Class
 * names lie; roles do not.
 *
 * @param {any[]} elements
 * @returns {boolean}
 */
export function hasVisibleSpinner(elements) {
  for (const element of elements ?? []) {
    if (!element?.visible) continue;
    if (BUSY_ROLES.has(String(element.role))) return true;
    if (BUSY_NAMES.test(String(element.name ?? ""))) return true;
  }
  return false;
}

/**
 * Wait until the page has genuinely stopped changing.
 *
 * Never throws. A timeout returns `{settled: false, reason}` so the caller can
 * decide whether to act anyway and report the uncertainty, which is strictly
 * better than either hanging or pretending.
 *
 * @param {SettleContext} ctx
 * @param {{timeoutMs?: number, decayMs?: number, sampleIntervalMs?: number, signal?: {aborted: boolean}}} [options]
 * @returns {Promise<SettleResult>}
 */
export async function settle(ctx, options = {}) {
  const {
    timeoutMs = DEFAULT_TIMEOUT_MS,
    decayMs = NETWORK_IDLE_DECAY_MS,
    sampleIntervalMs = SAMPLE_INTERVAL_MS,
    signal,
  } = options;
  const now = ctx.now ?? (() => Date.now());
  const started = now();

  let lastRequestAt = now();
  let samples = 0;
  let previousFingerprint = null;
  let previousSampleAt = 0;
  let fingerprint = null;
  let readyState = "unknown";
  let inFlight = 0;
  let spinner = false;
  /** @type {string[]} */
  const unmet = [];

  while (true) {
    if (signal?.aborted) {
      return {
        settled: false,
        waitedMs: now() - started,
        reason: "aborted",
        evidence: { readyState, inFlight, quietMs: now() - lastRequestAt, spinner, fingerprint, samples },
      };
    }

    // --- sample every condition ---------------------------------------
    try {
      readyState = String((await ctx.readReadyState())?.readyState ?? "unknown");
    } catch {
      // A page that refuses the read is not evidence of instability.
      readyState = "complete";
    }
    try {
      inFlight = Number(await ctx.inFlightRequests()) || 0;
      if (inFlight > 0) lastRequestAt = now();
    } catch {
      inFlight = 0;
    }

    /** @type {any[]} */
    let elements = [];
    try {
      elements = await ctx.sampleStructure();
    } catch {
      elements = [];
    }
    spinner = hasVisibleSpinner(elements);
    fingerprint = structuralFingerprint(elements);

    // The stability test needs two samples at least `sampleIntervalMs` apart.
    // Enforced on the clock rather than by slowing the poll, so a fast poll
    // cannot produce two samples 50 ms apart and call the page stable. Until
    // then the fingerprint is "not yet comparable", which counts as unmet rather
    // than as a pass — declaring stability from one sample is the bug this
    // condition exists to prevent.
    const sampledAt = now();
    if (previousFingerprint !== null && fingerprint === previousFingerprint) {
      // Only advance the window on a MATCH. Updating the timestamp on every poll
      // would measure the gap between the last two polls — always one poll
      // interval — so the window could never be reached however long the page sat
      // still, and nothing would ever settle.
      if (sampledAt - previousSampleAt >= sampleIntervalMs) samples += 1;
    } else {
      // A different structure restarts the window: these are not two samples of
      // the same page.
      samples = 0;
      previousSampleAt = sampledAt;
    }
    previousFingerprint = fingerprint;

    const quietMs = now() - lastRequestAt;
    unmet.length = 0;
    if (readyState !== "complete") unmet.push("readyState");
    if (inFlight > 0) unmet.push("inFlight");
    if (quietMs < decayMs) unmet.push("networkIdle");
    if (spinner) unmet.push("spinner");
    if (samples < 1) unmet.push("domStable");

    if (!unmet.length) {
      return {
        settled: true,
        waitedMs: now() - started,
        reason: "settled",
        evidence: { readyState, inFlight, quietMs, spinner, fingerprint, samples },
      };
    }

    if (now() - started >= timeoutMs) {
      return {
        settled: false,
        waitedMs: now() - started,
        // Named, so the caller can report WHY it is uncertain rather than
        // returning a bare "timed out".
        reason: unmet.join("+"),
        evidence: { readyState, inFlight, quietMs, spinner, fingerprint, samples },
      };
    }

    await ctx.sleep(POLL_INTERVAL_MS);
  }
}
