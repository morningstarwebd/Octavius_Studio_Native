// `actions/verify.mjs` - postcondition evidence (C19).
//
// An action that reports success because it did not throw has verified nothing.
// `Input.dispatchMouseEvent` returns `{}` whether it hit a button, hit the
// backdrop behind the button, or hit a cookie banner on top of it. The browser
// will cheerfully accept a click at coordinates where nothing is listening.
//
// So every action carries a postcondition, and the evidence for it is collected
// from the page afterwards. The distinction that matters:
//
//   "the click was dispatched"  -> always true, worthless
//   "the URL changed to /results" -> evidence
//   "a node named 'Results' now exists" -> evidence
//   "the focused element is the one I asked for" -> evidence
//
// When the evidence does not arrive, the result is `verified: false` WITH the
// reason. That is not a failure to be swallowed — it is the single most useful
// signal the action layer produces, because it distinguishes "the page did not
// respond" from "the page responded to something else".
//
// Credentials are the hard case: a password field's value must never be read
// back, not even to compare. §102. For those the evidence is LENGTH ONLY, and
// even that is reported as a count rather than a value.

/**
 * The full read surface. Split into narrow per-check types below so a caller that
 * only verifies a navigation is not forced to supply a focus reader it will never
 * use — and so a missing reader is a type error rather than a runtime surprise.
 *
 * @typedef {object} VerifyContext
 * @property {() => Promise<{url: string, title: string}>} readPage
 * @property {() => Promise<any[]>} readElements
 * @property {() => Promise<{backendNodeId: number, role: string, name: string} | null>} readFocus
 * @property {(backendNodeId: number) => Promise<{value: string | null, credential: string} | null>} readValue
 */

/**
 * The readers each check needs. All optional, because a caller verifying only a
 * navigation should not have to supply a focus reader — and because a MISSING
 * reader is reported as a failed check naming the reader, which is far more
 * useful than a `TypeError` from inside the verifier.
 *
 * @typedef {{readPage?: VerifyContext["readPage"]}} NavigationContext
 * @typedef {{readElements?: VerifyContext["readElements"]}} ElementContext
 * @typedef {{readFocus?: VerifyContext["readFocus"]}} FocusContext
 * @typedef {{readValue?: VerifyContext["readValue"]}} ValueContext
 */

/**
 * @typedef {object} Evidence
 * @property {string} kind
 * @property {boolean} ok
 * @property {string} detail
 * @property {Record<string, any>} [data]
 */

/**
 * @typedef {object} VerifyResult
 * @property {boolean} verified
 * @property {Evidence[]} evidence
 * @property {string} summary
 */

/**
 * @param {string} kind
 * @param {boolean} ok
 * @param {string} detail
 * @param {Record<string, any>} [data]
 * @returns {Evidence}
 */
function ev(kind, ok, detail, data) {
  return { kind, ok, detail, data };
}

/**
 * @param {Evidence[]} evidence
 * @returns {VerifyResult}
 */
function finish(evidence) {
  const passed = evidence.filter((e) => e.ok);
  const failed = evidence.filter((e) => !e.ok);
  return {
    verified: failed.length === 0,
    evidence,
    summary: failed.length
      ? failed.map((e) => e.detail).join("; ")
      : passed.map((e) => e.detail).join("; ") || "no postcondition was declared",
  };
}

/**
 * Did the click navigate?
 *
 * URL comparison is the strongest available signal and the cheapest. A same-page
 * interaction does not navigate, so this is only a postcondition for actions that
 * are *expected* to navigate.
 *
 * @param {NavigationContext} ctx
 * @param {{url: string}} before
 * @returns {Promise<Evidence>}
 */
export async function verifyNavigation(ctx, before) {
  if (!ctx.readPage) return ev("navigation", false, "no page reader was supplied, so navigation cannot be verified");
  const after = await ctx.readPage();
  const changed = after.url !== before.url;
  return ev(
    "navigation",
    changed,
    changed
      ? `the page navigated to ${after.url}`
      : `expected a navigation from ${before.url} but the URL is still ${after.url}`,
    { from: before.url, to: after.url },
  );
}

/**
 * Did something new appear?
 *
 * Compared by REF, not by index or by name: refs are the only handles stable
 * across a re-render, and a name comparison would pass when a page reuses the
 * same label for different content.
 *
 * @param {ElementContext} ctx
 * @param {{refs: string[]}} before
 * @param {RegExp} [namePattern] an additional expectation on the new element
 * @returns {Promise<Evidence>}
 */
export async function verifyElementAppeared(ctx, before, namePattern) {
  if (!ctx.readElements) return ev("elementAppeared", false, "no element reader was supplied, so this cannot be verified");
  const elements = await ctx.readElements();
  const seen = new Set(before.refs);
  const fresh = elements.filter((element) => element?.ref && !seen.has(element.ref));
  if (!fresh.length) {
    return ev("elementAppeared", false, `no new element appeared (still ${elements.length} on the page)`);
  }
  if (namePattern) {
    const match = fresh.find((element) => namePattern.test(String(element.name ?? "")));
    if (!match) {
      return ev(
        "elementAppeared",
        false,
        `new elements appeared but none matched ${namePattern}: ${fresh
          .slice(0, 3)
          .map((e) => `"${e.name}"`)
          .join(", ")}`,
        { fresh: fresh.map((e) => e.name) },
      );
    }
    return ev("elementAppeared", true, `"${match.name}" appeared`, { ref: match.ref });
  }
  return ev("elementAppeared", true, `${fresh.length} new element(s) appeared`, {
    names: fresh.slice(0, 3).map((e) => e.name),
  });
}

/**
 * Did the click leave focus where it was asked to?
 *
 * @param {FocusContext} ctx
 * @param {{role: string, name: string}} expected
 * @returns {Promise<Evidence>}
 */
export async function verifyFocus(ctx, expected) {
  if (!ctx.readFocus) return ev("focus", false, "no focus reader was supplied, so this cannot be verified");
  const focused = await ctx.readFocus();
  if (!focused) return ev("focus", false, "nothing has focus after the click");
  const roleOk = String(focused.role) === String(expected.role);
  const nameOk = !expected.name || String(focused.name ?? "") === String(expected.name);
  const ok = roleOk && nameOk;
  return ev(
    "focus",
    ok,
    ok
      ? `focus landed on ${focused.role} "${focused.name}"`
      : `focus landed on ${focused.role} "${focused.name}", expected ${expected.role} "${expected.name}"`,
    { focused: { role: focused.role, name: focused.name } },
  );
}

/**
 * Did the typed text land?
 *
 * For a credential the VALUE IS NEVER COMPARED OR REPORTED — only that
 * something of the expected length is present. Reading a password back to check
 * a length would put it in this process's memory, in a log line, and eventually
 * in a transcript, which is the thing §102 exists to prevent.
 *
 * @param {ValueContext} ctx
 * @param {{backendNodeId: number, text: string, credential: string}} expected
 * @returns {Promise<Evidence>}
 */
export async function verifyTypedValue(ctx, expected) {
  if (!ctx.readValue) return ev("typedValue", false, "no value reader was supplied, so this cannot be verified");
  const state = await ctx.readValue(expected.backendNodeId);
  if (!state) return ev("typedValue", false, "the field disappeared after typing");

  if (state.credential && state.credential !== "none") {
    // Length only. Never the value, never a prefix, never a hash of it.
    const length = String(state.value ?? "").length;
    const wanted = expected.text.length;
    const ok = length === wanted;
    return ev(
      "typedValue",
      ok,
      ok
        ? `the ${state.credential} field holds ${length} character(s)`
        : `the ${state.credential} field holds ${length} character(s), expected ${wanted}`,
      { length, credential: state.credential },
    );
  }

  const ok = String(state.value ?? "") === expected.text;
  return ev(
    "typedValue",
    ok,
    ok ? "the field holds the expected text" : "the field does not hold the expected text",
    { length: String(state.value ?? "").length },
  );
}

/**
 * Did a result set appear?
 *
 * Checked structurally (a list grew) rather than by looking for the word
 * "results", which appears in a page's chrome whether or not anything loaded.
 *
 * @param {ElementContext} ctx
 * @param {{count: number}} before
 * @returns {Promise<Evidence>}
 */
export async function verifyResultsAppeared(ctx, before) {
  if (!ctx.readElements) return ev("resultsAppeared", false, "no element reader was supplied, so this cannot be verified");
  const elements = await ctx.readElements();
  const lists = elements.filter((e) => e?.role === "list" || e?.role === "listitem").length;
  const ok = lists > before.count;
  return ev(
    "resultsAppeared",
    ok,
    ok ? `${lists - before.count} result element(s) appeared` : `no new results (still ${lists})`,
    { before: before.count, after: lists },
  );
}

/**
 * Run the postcondition for one action.
 *
 * There is deliberately no default. An action with no declared postcondition
 * returns `verified: false` with "no postcondition was declared", because a
 * silent `true` is how an action layer ends up claiming a click worked.
 *
 * @param {Partial<VerifyContext>} ctx only the reader the chosen postcondition needs
 * @param {string} action
 * @param {any} input the same input the action was given
 * @param {any} [before] the pre-action snapshot
 * @returns {Promise<VerifyResult>}
 */
export async function verifyPostcondition(ctx, action, input, before) {
  switch (action) {
    case "navigate":
      return finish([await verifyNavigation(ctx, { url: before?.url ?? "" })]);
    case "click":
    case "doubleClick":
    case "submit":
      // A click's postcondition depends on what was clicked, and only the caller
      // knows. If the caller declared nothing, that is reported as unverified.
      if (input?.expectNavigation) return finish([await verifyNavigation(ctx, { url: before?.url ?? "" })]);
      if (input?.expectElement) {
        return finish([await verifyElementAppeared(ctx, { refs: before?.refs ?? [] }, input.expectElement)]);
      }
      if (input?.expectFocus) return finish([await verifyFocus(ctx, input.expectFocus)]);
      if (input?.expectResults) {
        return finish([await verifyResultsAppeared(ctx, { count: before?.listCount ?? 0 })]);
      }
      return finish([
        ev(
          "declared",
          false,
          `a ${action} declared no postcondition, so its effect is unverified - pass expectNavigation, expectElement, expectFocus or expectResults`,
        ),
      ]);
    case "type":
      return finish([await verifyTypedValue(ctx, input)]);
    case "download":
      return finish([await verifyDownload(ctx, input)]);
    default:
      return finish([ev("declared", false, `no postcondition is defined for "${action}"`)]);
  }
}

/**
 * Did a download actually start?
 *
 * A download guid is the only evidence that matters: a click on a download link
 * can be intercepted, blocked by a popup blocker, or turn into a navigation to
 * an HTML error page, and all three look identical to the click that worked.
 *
 * @param {Partial<VerifyContext> & {readDownloads?: () => Promise<{guid: string, state: string}[]>}} ctx
 * @param {{guid: string}} expected
 * @returns {Promise<Evidence>}
 */
export async function verifyDownload(ctx, expected) {
  if (!ctx.readDownloads) {
    return ev("download", false, "no download reader was supplied, so this cannot be verified");
  }
  const downloads = await ctx.readDownloads();
  const found = downloads.find((d) => d.guid === expected.guid);
  if (!found) {
    return ev("download", false, `no download was started for guid ${expected.guid}`);
  }
  const ok = found.state === "completed" || found.state === "inProgress";
  return ev(
    "download",
    ok,
    ok ? `download ${found.guid} is ${found.state}` : `download ${found.guid} is ${found.state}`,
    { guid: found.guid, state: found.state },
  );
}
