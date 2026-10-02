// Structured observation with budgets, deltas, credential safety and trust tags.
// Pure DOM-shape logic; CDP evaluate is injected so this is unit-testable.

/** Session identity as handed over by Rust in `session.open`. */
export const MAX_ELEMENTS = 160;
export const MAX_TEXT_CHARS = 6000;
export const MAX_NAME_CHARS = 160;

/**
 * @typedef {object} SessionInfo
 * @property {string} sessionId
 * @property {string} surfaceId
 * @property {string} [profileId]
 * @property {string} [downloadPath]
 */

/** @typedef {object} TabInfo @property {string} id @property {"agent"|"user"} [owner] */

/** @typedef {object} PageInfo @property {string} id @property {"agent"|"user"} owner */

/**
 * One interactive element as scraped from the page. `value` is absent for
 * credential fields by construction — that is the whole point of §102.
 * @typedef {object} ScrapedElement
 * @property {string} id
 * @property {string} role
 * @property {string} name
 * @property {string} [value]
 * @property {boolean} [credential]
 * @property {boolean} enabled
 * @property {boolean} visible
 */

/**
 * One `page.links` row. This shape is FROZEN: `search.rs:50-54` deserializes
 * it and `research-extraction-contract.test.ts:85-91` pins it.
 * @typedef {object} PageLink
 * @property {string} text
 * @property {string} href
 * @property {string} context
 */

/**
 * @typedef {object} ObservationInput
 * @property {SessionInfo} session
 * @property {TabInfo} tab
 * @property {PageInfo} page
 * @property {string} url
 * @property {string} origin
 * @property {string} title
 * @property {boolean} loading
 * @property {string} lifecycle
 * @property {string} authState
 * @property {ScrapedElement[]} elements
 * @property {string} text
 * @property {Observation | null} [prev]
 */

/**
 * The legacy flat observation carried on the wire. Superseded by PageModel v2 in
 * Phase 2; retained unchanged here so Phase 0/1 are behaviour-neutral.
 * @typedef {object} Observation
 * @property {string} session_id
 * @property {string} surface_id
 * @property {string} page_state_id
 * @property {string} active_tab_id
 * @property {string} owner
 * @property {string} url
 * @property {string} origin
 * @property {string} title
 * @property {boolean} loading
 * @property {string} lifecycle
 * @property {string} auth_state
 * @property {ScrapedElement[]} elements
 * @property {string} relevant_text
 * @property {boolean} changed_since_previous_state
 * @property {"untrusted-web-content"} trust
 * @property {{added: string[], removed: string[], textChanged: boolean}} delta
 */

/** The D5 regression guard: `trust` is transported, never re-asserted downstream. */
export const TRUST_TAG = "untrusted-web-content";

/**
 * @param {ObservationInput} input
 * @returns {Observation}
 */
export function buildObservation({
  session,
  tab,
  page,
  url,
  origin,
  title,
  loading,
  lifecycle,
  authState,
  elements,
  text,
  prev,
}) {
  const prevElements = prev?.elements ?? [];
  const prevIds = new Set(prevElements.map((e) => e.id));
  const nextIds = new Set(elements.map((e) => e.id));
  const added = elements.filter((e) => !prevIds.has(e.id)).map((e) => e.id);
  const removed = prevElements.filter((e) => !nextIds.has(e.id)).map((e) => e.id);
  const textChanged = (prev?.relevant_text ?? "") !== text;
  const changed = added.length > 0 || removed.length > 0 || textChanged || prev == null;
  return {
    session_id: session.sessionId,
    surface_id: session.surfaceId,
    page_state_id: page.id,
    active_tab_id: tab.id,
    owner: page.owner,
    url,
    origin,
    title,
    loading: !!loading,
    lifecycle,
    auth_state: authState,
    elements,
    relevant_text: text,
    changed_since_previous_state: changed,
    trust: TRUST_TAG,
    delta: { added, removed, textChanged },
  };
}

/**
 * Element ids are interpolated into a `Runtime.evaluate` expression, so they are
 * an injection surface. Strip everything outside `[A-Za-z0-9_-]`.
 * @param {unknown} id
 * @returns {string}
 */
export function sanitizeElementId(id) {
  return String(id ?? "").replace(/[^a-zA-Z0-9_-]/g, "");
}

// Page-side scraper source (injected via Runtime.evaluate). Notes:
// - password/otp fields are flagged credential:true and their value is NEVER returned.
// - naming is bounded; text is bounded; refs are stable per observe() call.
// LEGACY scraper — retained only so `browser_observe` keeps working until
// Phase 6 migrates its callers, after which this file is deleted (plan 2.12).
//
// **D3 is fixed here.** The loop below used to write `data-octavius-ref` onto
// every interactive node on every call:
//
//     for (const [index, node] of nodes.entries())
//       node.setAttribute('data-octavius-ref', 'e' + index);
//
// That meant perception *perturbed the environment it was measuring*: a page
// could behave differently under the agent than under the human, and refs were
// positional, so inserting one element at the top of a 200-element list produced
// a 200-added/200-removed diff storm. Both are now handled properly —
// `perception/refs.mjs` gives state-scoped stable refs keyed on
// `backendDOMNodeId`, and `perception/diff.mjs` diffs by ref identity.
//
// The attribute is still *read* below for compatibility with the old selector
// path in `adapter.mjs:click`/`type`, which Phase 3 (C18) deletes in favour of
// real CDP input. Nothing writes it any more, and
// `test/perception-capture.test.mjs` asserts no perception module writes either.
export const SCRAPER_SOURCE = `(() => {
  const nodes = [...document.querySelectorAll('a,button,input,textarea,select,[role="button"],[role="link"],[role="textbox"]')].slice(0, ${MAX_ELEMENTS});
  const isCredential = (node) => {
    const t = (node.getAttribute('type') ?? '').toLowerCase();
    const name = ((node.getAttribute('name') ?? '') + ' ' + (node.getAttribute('id') ?? '') + ' ' + (node.getAttribute('aria-label') ?? '')).toLowerCase();
    return t === 'password' || /otp|one-time|2fa|mfa|verification-code|recovery-code/.test(name);
  };
  return {
    url: location.href, title: document.title, origin: location.origin,
    readyState: document.readyState,
    text: (document.body?.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, ${MAX_TEXT_CHARS}),
    hasPasswordField: !!document.querySelector('input[type="password"]'),
    elements: nodes.map((node, index) => {
      const credential = node.tagName === 'INPUT' && isCredential(node);
      return {
        // Read-only. The ref is whatever the page already had, or a positional
        // fallback for the legacy selector path — never written to the DOM.
        id: node.getAttribute('data-octavius-ref') ?? ('e' + index),
        role: node.getAttribute('role') ?? node.tagName.toLowerCase(),
        name: (node.getAttribute('aria-label') ?? node.innerText ?? (credential ? '' : node.value) ?? '').replace(/\\s+/g, ' ').trim().slice(0, ${MAX_NAME_CHARS}),
        value: credential ? undefined : ('value' in node ? String(node.value ?? '').slice(0, ${MAX_NAME_CHARS}) : undefined),
        credential: credential || undefined,
        enabled: !node.disabled,
        visible: !!(node.offsetWidth || node.offsetHeight || node.getClientRects().length),
      };
    }),
  };
})()`;

/**
 * Legacy two-state auth detection. Phase 2 replaces this with the real
 * five-state `perception/auth.mjs`; this signature is pinned by C2's
 * characterisation test so the Phase 2 diff is provably intentional.
 * @param {{hasPasswordField?: boolean, url?: string}} input
 * @returns {"required" | "unknown"}
 */
export function detectAuthState({ hasPasswordField, url }) {
  void url;
  if (hasPasswordField) return "required";
  return "unknown";
}

