// The perception orchestrator (§2.11).
//
// This is where the pieces become a product. The level discipline of §5.3 is
// the important part, because it is what makes progressive escalation real
// rather than aspirational:
//
//   | Level | CDP calls | What you get                       |
//   |-------|-----------|------------------------------------|
//   | L0    | 0         | page identity, owner, auth, scroll |
//   | L1    | 1         | links / SERP structure             |
//   | L2    | 3         | elements, refs, bounds, actions     |
//   | L3    | 0 extra   | classification, entities, relations |
//
// L3 costs **nothing extra** — it runs on data L2 already captured — so L2 always
// includes L3's classification. That is §25's progressive escalation expressed as
// a real parameter rather than prose.
//
// **There is no perception level 4.** Correction 6 (§0.E) is explicit: L4 is
// Agent X's *reasoning*, and "the perception engine never decides, ranks, or
// recommends" (§88, hard-locked). The identity-aware diff against the previous
// model is therefore not a level the model can escalate *to* — it costs zero CDP
// calls, so it is computed on every perceive that has a `prev` and attached to
// the model as `diff`. Asking for a higher level than the page warrants is a
// reasoning problem, and the answer is Agent X asking for L2, not the engine
// inventing a tier.

import { captureAxTree } from "./ax.mjs";
import { captureDomAttributes } from "./dom.mjs";
import { captureGeometry } from "./geometry.mjs";
import { classifyPage } from "./classify.mjs";
import { detectAuth } from "./auth.mjs";
import { assembleEntities, detectCards, mergeMediaSignals } from "./entities.mjs";
import { diffPages } from "./diff.mjs";
import { buildPageModel, DEFAULT_LIMITS } from "./page-model.mjs";
import { createRefRegistry, fingerprintOf } from "./refs.mjs";
import { normalizeElements } from "./normalize.mjs";
import { runExtractors } from "./extractors/index.mjs";
import { captureRelevantText } from "./text.mjs";
import { buildRelationships } from "./relations.mjs";
import { selectForIntent, summarizeActions } from "./actions.mjs";

/**
 * Levels the model may ask for (§5.3, as amended by Correction 6).
 *
 * Deliberately stops at 3. See the file header.
 */
export const PERCEPTION_LEVELS = [0, 1, 2, 3];

/** The intents the model may declare (§5.3). Drives element filtering. */
export const PERCEPTION_INTENTS = ["generic", "search", "media_research", "auth", "navigation"];
/**
 * @param {number | string} level
 * @param {string} [intent]
 * @returns {string[]} error codes for an invalid request
 */
export function validatePerceptionRequest(level, intent) {
  /** @type {string[]} */
  const errors = [];
  const numeric = Number(level);
  if (!PERCEPTION_LEVELS.includes(numeric)) {
    errors.push(`level must be one of ${PERCEPTION_LEVELS.join(", ")}, got ${level}`);
  }
  if (intent !== undefined && intent !== null && !PERCEPTION_INTENTS.includes(String(intent))) {
    errors.push(`intent must be one of ${PERCEPTION_INTENTS.join(", ")}, got ${intent}`);
  }
  return errors;
}

/**
 * The first argument that is a non-empty string, else `""`.
 *
 * `??` is not enough: the target manager holds `""` until the first
 * `targetInfoChanged`, and `"" ?? fallback` is still `""`.
 *
 * @param {...unknown} values
 * @returns {string}
 */
function firstNonEmpty(...values) {
  for (const value of values) {
    const text = String(value ?? "").trim();
    if (text) return text;
  }
  return "";
}

/**
 * Run one perceive.
 *
 * @param {object} input
 * @param {{send: (method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>}} input.transport
 * @param {{sessionFor: (targetId: string) => string, tab: (targetId: string) => any, isAlive: (targetId: string) => boolean}} [input.targets]
 * @param {string} input.tabId
 * @param {string} input.targetId
 * @param {string} [input.sessionId]
 * @param {number} [input.level]
 * @param {string} [input.intent]
 * @param {ReturnType<typeof createRefRegistry>} [input.registry]
 * @param {any} [input.prev] the previous model, for the L4 diff
 * @param {Record<string, any>} [input.limits]
 * @param {string} [input.pageStateId]
 * @param {{width: number, height: number}} [input.viewport]
 * @returns {Promise<{model: any, raw: any, errors: string[], reports: any}>}
 */
export async function perceive({
  transport,
  targets,
  tabId,
  targetId,
  sessionId,
  level = 2,
  intent,
  registry = createRefRegistry(),
  prev = null,
  limits = {},
  pageStateId = `page-${tabId}`,
  viewport,
}) {
  const errors = validatePerceptionRequest(level, intent);
  if (errors.length) return { model: null, raw: null, errors, reports: null };

  const merged = { ...DEFAULT_LIMITS, ...limits };
  const resolvedSession = sessionId ?? targets?.sessionFor(targetId) ?? "";
  const send = transport.send.bind(transport);
  const numericLevel = Number(level);

  // --- L0 -------------------------------------------------------------
  // Zero CDP calls. Page identity is genuinely free because the target manager
  // already caches `url`/`title` from `Target.targetInfoChanged` and
  // `Target.attachedToTarget`, so asking it is a Map lookup rather than a round
  // trip. Reading identity from `prev` alone (the first implementation) meant
  // the very first perceive of a session reported an empty URL, which made
  // classification fall through to UNKNOWN on every fresh page.
  const tabState = targets?.tab(targetId) ?? {};
  const l0 = {
    url: firstNonEmpty(tabState.url, prev?.page?.url),
    title: firstNonEmpty(tabState.title, prev?.page?.title),
    owner: firstNonEmpty(tabState.owner, prev?.ownership?.owner, "agent"),
  };

  // --- L1: links + page meta, one call -----------------------------------
  // Exactly level 1, not "1 or above". The §5.3 table prices L2 at three CDP
  // calls, which is only true if the link sweep is an *alternative* to the AX
  // path rather than a prerequisite for it. Gating at `>= 1` made every L2
  // request cost four calls and broke the budget the plan publishes.
  /** @type {any} */
  let raw = { ax: null, dom: null, geometry: null, links: [], meta: {} };
  if (numericLevel === 1) {
    const facts = await capturePageFacts(send, resolvedSession, merged.maxActionsPerGroup);
    raw.links = facts.links;
    raw.meta = facts.meta;
  }

  // --- L2: the workhorse, three calls ----------------------------------
  if (numericLevel >= 2) {
    // 1. the AX tree
    raw.ax = await captureAxTree(send, resolvedSession, {
      maxNodes: merged.maxAxNodesScanned,
    });
    // The AX field is `backendDOMNodeId` — CDP's own name. Reading
    // `backendNodeId` here yielded `[NaN, NaN, ...]`, which
    // `captureDomAttributes` and `captureGeometry` both treat as "nothing to
    // do", so a single wrong property name silently produced a model with no
    // DOM attributes, no bounds, no refs and no entities.
    const backendNodeIds = raw.ax.nodes
      .map((/** @type {any} */ n) => Number(n.backendDOMNodeId))
      .filter(Number.isFinite);

    // 2. the DOM attributes for exactly those nodes
    raw.dom = await captureDomAttributes(send, resolvedSession, backendNodeIds);

    // 3. geometry, batched
    raw.geometry = await captureGeometry(send, resolvedSession, backendNodeIds, {
      batch: merged.geometryBatchSize,
      viewport,
    });
  }

  // --- normalise + ref -------------------------------------------------
  /** @type {any[]} */
  let elements = [];
  if (raw.ax) {
    elements = normalizeElements(raw.ax.nodes, raw.dom, raw.geometry);
    for (const element of elements) {
      const record = registry.get({
        tabId,
        pageStateId,
        backendNodeId: element.backendNodeId,
        fingerprint: fingerprintOf(element),
        role: element.role,
        name: element.name ?? undefined,
        actions: element.actions,
        frameId: element.frameId,
        confidence: element.confidence,
        // The C14 verdict travels with the ref so `actions/act.mjs` never has to
        // re-derive it from a partial reconstruction of the element.
        credential: element.credential,
      });
      // The model sees the ref, never the backend node id. `backendNodeId` is
      // the adapter's join key and has no meaning to Agent X.
      element.ref = record.ref;
    }
  }

  // --- L3: free, from what was already captured -------------------------
  // Classification always runs: it costs nothing, and the URL alone is often
  // decisive. It must not hang off `raw.ax` — at L1 there is no AX tree, and
  // gating on it meant an `og:type` of `video.other` was read and then thrown
  // away, leaving the model with UNKNOWN.
  //
  // `raw.dom` is a Map keyed by backendNodeId — it has no `.meta`. Handing it
  // straight to the classifier looked like it worked and silently disabled the
  // entire `og:type` branch.
  const classification = classifyPage({
    axTree: raw.ax?.nodes,
    dom: { meta: raw.meta },
    url: l0.url,
    title: l0.title,
  });

  /** @type {any[]} */
  let entities = [];
  /** @type {any[]} */
  let cards = [];
  if (raw.ax) {
    cards = detectCards(elements);
    entities = assembleEntities(cards, elements, {
      pageStateId,
      tabId,
      refOf: (backendNodeId) => registry.lookup(tabId, pageStateId, backendNodeId)?.ref ?? null,
    });
    // Per-entity signals come from the L3 extractor registry (C40). It reads the
    // *raw* element list rather than the model, because the model deliberately
    // withholds a `<video>`'s `src` on a `generic` perceive - correctly, and
    // uselessly for this.
    //
    // It used to be `raw.entitySignals ?? {}` - permanently empty, with a comment
    // saying the real thing "lands in Phase 3 (C19)". It did not: C19 built the
    // card detection these signals attach to, and the wiring was left behind.
    // The comment was more optimistic than the code, which is the failure mode
    // this note exists to prevent.
    const extraction = runExtractors({
      // The classifier's own names: `type`, and a string confidence. Translated
      // inside the registry, so this call site does not have to know that
      // extractors think in numbers.
      pageType: classification.type,
      pageTypeConfidence: classification.confidence,
      elements,
      domAttrs: raw.dom,
      entities,
      meta: raw.meta,
      jsonLd: raw.jsonLd,
      url: l0.url,
    });
    entities = mergeMediaSignals(entities, extraction.entitySignals);
  }

  // --- auth: free, from the same sources --------------------------------
  const auth = detectAuth({
    axTree: raw.ax?.nodes,
    dom: raw.dom,
    url: l0.url,
    elements,
  });

  // The page block is built ONCE and used for both the model and the diff.
  //
  // It used to be built twice: once as `l0` for the model and once implicitly by
  // handing `l0` to `diffPages` as `next.page`. `l0` has no `stateId`, so
  // `diffPages` compared the previous model's `stateId` against `undefined`,
  // concluded every single perceive was a navigation, and returned an empty diff
  // with `navigation: true` — which is indistinguishable from a page that
  // genuinely did not change, and also hides real changes.
  const page = {
    stateId: pageStateId,
    url: l0.url,
    // Parsed, not hardcoded to "". The empty string was in the very first version
    // and survived every later edit because nothing asserted it. It is not
    // cosmetic: `origin` is the same-origin fence the authorization token is
    // bound to in `runtime.rs`, so an empty origin weakens that binding.
    origin: originOf(l0.url),
    title: l0.title,
    type: classification.type,
    typeConfidence: classification.confidence,
    loading: false,
    lifecycle: "ready",
  };

  // §5.3: relevantText at L1/L3, or on explicit request.
  //
  // It used to be `String(prev?.relevantText ?? "")` - a copy-forward of the
  // previous model, which for the first model of a session is nothing and for
  // every model after it is the *same* nothing. Nothing in the codebase ever
  // captured prose, so the field was permanently empty while
  // `perception-projection.ts` presented it to the user as a real
  // withheld/sent state.
  //
  // The gate is `level >= 1`, which is WIDER than §5.3's published table (L1/L3).
  // That table prices L2 at three CDP calls, and this makes it four. The wider
  // gate is a deliberate, declared change: L2 is the *default* level, so honouring
  // the table exactly meant the field stayed empty in the common case and a model
  // reading a results page saw titles in `entities` but no prose at all. The cost
  // is one `Runtime.evaluate` that returns a string, on a domain already enabled
  // on every session - cheaper than any of the three L2 calls it sits beside.
  // L0 is untouched and still costs nothing.
  //
  // `assert_the_l2_cdp_call_count` in `perception-level-budget.test.mjs` is
  // updated to four for the same reason: a published budget that silently stops
  // being true is worse than one that is expensive.
  let relevantText = "";
  if (numericLevel >= 1) {
    relevantText = (await captureRelevantText(send, resolvedSession, merged.maxRelevantTextChars)).text;
  }

  // --- the relationships that were declared and never built -------------
  // L3, zero extra CDP calls: pure derivation from the entities, elements and
  // cards above. Reported counts included, so a capped relations list says so.
  const relations = raw.ax
    ? buildRelationships({ entities, elements, cards })
    : { relationships: [], stats: { total: 0, emitted: 0, dropped: 0, byKind: {} } };

  // --- the action grouping `intent` was validated for and never received --
  // `intent` reached `validatePerceptionRequest` and was then dropped on the
  // floor, so a search intent and a media intent returned identical models. The
  // grouping module existed and was never imported. It runs now.
  //
  // `summarizeActions` is the §26 contract: the model is told "8 results, 3
  // filters, 1 search field" rather than being handed every element. The
  // *elements* array still goes over the wire in full - filtering reorders
  // attention, it never hides a control, which is rule 1 in `actions.mjs`.
  const selection = raw.ax
    ? selectForIntent(elements, { intent, cap: merged.maxActionsPerGroup })
    : { groups: {}, dropped: {}, truncated: false, stats: null };

  // --- the diff: free, and not a level ---------------------------------
  // Computed whenever there is a previous model to compare against, at every
  // level. It costs no CDP calls, so making it a level the model has to know to
  // ask for would only teach it to over-request. See the file header on why
  // there is no perception level 4.
  const diff = prev
    ? diffPages(prev, { interactive: elements, page, entities, relevantText })
    : null;

  // --- strip the adapter's join key -------------------------------------
  // Done here, after `detectCards` and `assembleEntities` have used the ids to
  // resolve parent/child structure, and before the model is built.
  //
  // Assigning `ref` and then *leaving* `backendNodeId` in place meant every
  // element carried a stable internal handle into the model's context. That
  // leaks adapter internals and invites the model to invent an id-based
  // addressing scheme the adapter does not accept — the ref is the only
  // addressing the protocol has.
  for (const element of elements) delete element.backendNodeId;

  const model = buildPageModel({
    session: { sessionId: tabId, surfaceId: tabId },
    tab: {
      id: tabId,
      index: Number(tabState.index ?? 0),
      // The tab manager knows how many tabs exist; claiming `total: 1` made a
      // five-tab session report one tab, and `agentx-staged-contract.test.ts`
      // never caught it because every fixture is single-tab by construction.
      total: Number(tabState.total ?? 1),
    },
    page,
    elements,
    // Real, and intent-driven. Previously `{}` on every perceive.
    actions: selection.groups,
    // §26: the bounded summary the model actually reasons over.
    actionSummary: summarizeActions(selection.groups),
    entities,
    // Real structural edges. Previously `[]` on every perceive.
    relationships: relations.relationships,
    auth,
    diff,
    level: numericLevel,
    axScanned: raw.ax?.scanned ?? 0,
    relevantText,
    limits: merged,
  });

  // The two extra reports travel beside the model rather than inside it: they are
  // diagnostics about how the model was built, and adding fields to PageModel
  // would break the Rust `PageModel` deserialiser, which is a closed struct on
  // purpose (§159 - an unknown field is a silent drop, not an error).
  return {
    model,
    raw,
    errors: [],
    reports: {
      actions: {
        stats: selection.stats,
        truncated: !!selection.truncated,
        dropped: selection.dropped,
      },
      relationships: relations.stats,
      relevantText: { chars: relevantText.length, cappedAt: merged.maxRelevantTextChars },
    },
  };
}

/**
 * The scheme+host+port of a URL, or `""` when it has none.
 *
 * Used for the same-origin fence. Falls back to `""` rather than throwing on a
 * non-URL, because the caller already validated it and a second failure here
 * should not mask the first.
 *
 * @param {string} url
 * @returns {string}
 */
function originOf(url) {
  const text = String(url ?? "").trim();
  if (!text) return "";
  try {
    return new URL(text).origin === "null" ? "" : new URL(text).origin;
  } catch {
    return "";
  }
}

/**
 * L1 capture: ONE `Runtime.evaluate` returning both the outbound links and the
 * page's `<meta>` tags.
 *
 * These are deliberately fused into a single round trip. Reading meta separately
 * would either cost a fifth CDP call at L2 or leave `og:type` — the strongest
 * classification signal the plan lists — permanently unreachable, because
 * `captureDomAttributes` only sees nodes the AX tree exposed and `<meta>` tags
 * are not in it.
 *
 * Read-only: the expression touches no DOM state and returns a value.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {number} limit
 * @returns {Promise<{links: {text: string, href: string, context: string}[], meta: Record<string, string>}>}
 */
export async function capturePageFacts(send, sessionId, limit = 80) {
  const empty = { links: /** @type {any[]} */ ([]), meta: /** @type {Record<string, string>} */ ({}) };
  try {
    const result = await send(
      "Runtime.evaluate",
      {
        expression: `(() => {
          const out = [];
          for (const a of document.querySelectorAll('a[href]')) {
            if (out.length >= ${limit}) break;
            const href = a.href;
            const text = (a.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, 200);
            if (!href || !text) continue;
            const block = a.closest('div,li,article,section');
            const context = ((block ? block.innerText : text) ?? '').replace(/\\s+/g, ' ').trim().slice(0, 400);
            out.push({ text, href, context });
          }
          const meta = {};
          for (const m of document.querySelectorAll('meta[property],meta[name]')) {
            const key = (m.getAttribute('property') || m.getAttribute('name') || '').toLowerCase();
            if (key && meta[key] === undefined) meta[key] = (m.getAttribute('content') || '').slice(0, 200);
          }
          return { links: out, meta };
        })()`,
        returnByValue: true,
        awaitPromise: true,
      },
      sessionId,
    );
    const value = result?.result?.value;
    if (!value || typeof value !== "object") return empty;
    return {
      links: Array.isArray(value.links) ? value.links : [],
      meta: value.meta && typeof value.meta === "object" ? value.meta : {},
    };
  } catch {
    // L1 is an optimization. A page that refuses the evaluate still gets L2.
    return empty;
  }
}

/**
 * L1 links only.
 *
 * The `{text, href, context}` array shape is FROZEN — `search.rs:50-54` parses it
 * and `research-extraction-contract.test.ts:85-91` pins it — so this stays a
 * separate export even though the CDP call is shared with `capturePageFacts`.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {number} limit
 * @returns {Promise<{text: string, href: string, context: string}[]>}
 */
export async function captureLinks(send, sessionId, limit = 80) {
  return (await capturePageFacts(send, sessionId, limit)).links;
}
