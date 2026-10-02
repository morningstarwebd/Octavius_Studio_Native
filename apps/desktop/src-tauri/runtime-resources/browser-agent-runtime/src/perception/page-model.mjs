// PageModel v2 — the only thing Agent X receives (§5.3).
//
// Two properties of this file matter more than its size:
//
//   1. **`trust` is stamped here, once.** D5 was that the worker emitted `trust`
//      but `BrowserObservation` in Rust had no field for it, so serde dropped it
//      and the TypeScript client re-hardcoded the string. Stamping it in the one
//      module that assembles the model, and having a test assert it appears
//      exactly once, closes the downstream half of that bug.
//
//   2. **Truncation is declared, never silent.** §159: when a budget drops
//      elements, the model is told `truncated: true` and how many were dropped.
//      Silently dropping is how an agent concludes "there were only 12 results"
//      on a page that had 200 — a false negative the user never sees.

/** §5.4. All enforced in-worker and asserted by tests. */
export const DEFAULT_LIMITS = {
  maxAxNodesScanned: 2000,
  maxElementsEmitted: 200,
  maxEntitiesEmitted: 40,
  maxActionsPerGroup: 24,
  maxNameChars: 160,
  maxRelevantTextChars: 6000,
  maxPageModelBytes: 24000,
  maxIframesPerPerceive: 4,
  geometryBatchSize: 64,
};

/** The single source of the trust tag. Never re-asserted downstream. */
export const TRUST_TAG = "untrusted-web-content";

/**
 * @typedef {object} Budget
 * @property {number} level
 * @property {number} axScanned
 * @property {number} elementsEmitted
 * @property {number} entitiesEmitted
 * @property {number} bytes
 * @property {boolean} truncated
 * @property {number} [droppedElements]
 * @property {number} [droppedEntities]
 */

/**
 * @typedef {object} PageModel
 * @property {"untrusted-web-content"} trust
 * @property {object} session
 * @property {object} tab
 * @property {object} page
 * @property {object} navigation
 * @property {object} authentication
 * @property {object} ownership
 * @property {any[]} interactive
 * @property {Record<string, string[]>} actions
 * @property {string} actionSummary
 * @property {any[]} entities
 * @property {any[]} relationships
 * @property {string} relevantText
 * @property {any} diff
 * @property {Budget} budget
 */

/**
 * Assemble a PageModel v2.
 *
 * `level` is carried into the budget rather than filtering here: the orchestrator
 * decides which levels produce which fields, so this function stays a pure
 * assembler and every field's provenance is visible at the call site.
 *
 * @param {Record<string, any>} input
 * @returns {PageModel}
 */
export function buildPageModel({
  session,
  tab,
  page,
  elements = [],
  entities = [],
  relationships = [],
  actions = {},
  actionSummary = "",
  auth = { state: "unknown", signals: [] },
  navigation = { canGoBack: false, canGoForward: false, historyLength: 0 },
  ownership = { owner: "agent", since: 0 },
  scroll = { y: 0, height: 0, viewport: 0, atBottom: false },
  diff = null,
  level = 2,
  axScanned = 0,
  relevantText = "",
  limits = {},
}) {
  const merged = { ...DEFAULT_LIMITS, ...limits };

  /** @type {PageModel} */
  const model = {
    trust: TRUST_TAG,
    session: {
      sessionId: String(session?.sessionId ?? ""),
      surfaceId: String(session?.surfaceId ?? ""),
      activeTabId: String(tab?.id ?? ""),
    },
    tab: {
      tabId: String(tab?.id ?? ""),
      index: Number(tab?.index ?? 0),
      total: Number(tab?.total ?? 0),
      role: tab?.role ?? null,
    },
    page: {
      stateId: String(page?.stateId ?? "page-0"),
      url: String(page?.url ?? ""),
      origin: String(page?.origin ?? ""),
      title: String(page?.title ?? ""),
      type: String(page?.type ?? "UNKNOWN"),
      typeConfidence: page?.typeConfidence ?? "low",
      loading: !!page?.loading,
      lifecycle: String(page?.lifecycle ?? "ready"),
      scroll,
    },
    navigation,
    authentication: auth,
    ownership,
    interactive: elements,
    actions,
    // §26: a bounded "8 results, 3 filters, 1 search field" line. Empty means
    // "nothing was grouped", which on an L0/L1 perceive is the truth rather than
    // a failure.
    actionSummary: String(actionSummary ?? ""),
    entities,
    relationships,
    // §5.3: relevantText is only carried at L1/L3 or on request. The
    // orchestrator decides; this function just carries what it is given.
    relevantText: String(relevantText ?? "").slice(0, merged.maxRelevantTextChars),
    // The diff is not gated on `level`. It costs no CDP calls, so gating it
    // behind a level means the model has to know to ask for a level that does
    // not exist (there is no perception L4 — see Correction 6) in order to learn
    // what changed. `diff` is null only when there is genuinely no previous
    // model to compare against.
    diff: diff ?? null,
    budget: {
      level,
      axScanned,
      elementsEmitted: elements.length,
      entitiesEmitted: entities.length,
      bytes: 0,
      truncated: false,
    },
  };

  return applyBudget(model, merged);
}

/**
 * Apply the §5.4 budgets, reporting every truncation.
 *
 * Order matters: elements first, then entities, then the byte cap. A byte cap
 * that silently drops the tail of `interactive` would leave the model with refs
 * it cannot see, so it is reported the same way as any other truncation.
 *
 * @param {PageModel} model
 * @param {Partial<typeof DEFAULT_LIMITS> & Record<string, any>} limits
 * @returns {PageModel}
 */
export function applyBudget(model, limits) {
  const merged = { ...DEFAULT_LIMITS, ...limits };
  /** @type {PageModel} */
  const out = { ...model, budget: { ...model.budget } };

  if (out.interactive.length > merged.maxElementsEmitted) {
    const dropped = out.interactive.length - merged.maxElementsEmitted;
    out.interactive = out.interactive.slice(0, merged.maxElementsEmitted);
    out.budget.truncated = true;
    out.budget.droppedElements = (out.budget.droppedElements ?? 0) + dropped;
  }

  if (out.entities.length > merged.maxEntitiesEmitted) {
    const dropped = out.entities.length - merged.maxEntitiesEmitted;
    out.entities = out.entities.slice(0, merged.maxEntitiesEmitted);
    out.budget.truncated = true;
    // Was `droppedElements` — a copy-paste that made the two counters the same
    // number, so the model was told it had dropped N entities when it had
    // dropped N *elements*, and the real entity loss was never reported.
    out.budget.droppedEntities = (out.budget.droppedEntities ?? 0) + dropped;
  }

  // Per-group cap. Truncating a group is also a truncation: a model told
  // "SEARCH: e1..e24" and not told there were 40 would assume there are 24.
  for (const [group, refs] of Object.entries(out.actions)) {
    if (refs.length > merged.maxActionsPerGroup) {
      out.actions[group] = refs.slice(0, merged.maxActionsPerGroup);
      out.budget.truncated = true;
    }
  }

  // A frameId that is not in the AX tree is a cross-origin frame. Dropping it
  // with a `WEBAREA` placeholder is §56; inventing coordinates inside it is not.
  const frames = new Set(
    out.interactive.map((e) => e?.frameId).filter((f) => typeof f === "string" && f),
  );
  if (frames.size > merged.maxIframesPerPerceive) {
    const allowed = [...frames].slice(0, merged.maxIframesPerPerceive);
    for (const element of out.interactive) {
      if (element?.frameId && !allowed.includes(element.frameId)) {
        element.frameId = undefined;
        element.confidence = "low";
      }
    }
  }

  // Names are bounded here rather than at capture so a single long accessible
  // name cannot dominate the model.
  for (const element of out.interactive) {
    if (typeof element?.name === "string" && element.name.length > merged.maxNameChars) {
      element.name = `${element.name.slice(0, merged.maxNameChars - 1)}…`;
    }
  }

  out.budget.elementsEmitted = out.interactive.length;
  out.budget.entitiesEmitted = out.entities.length;
  out.budget.bytes = estimateBytes(out);
  // The byte cap is a *warning* threshold, not a hard slice: slicing a
  // serialised model would produce invalid JSON and a half-received object,
  // which is worse than a model that is told it is large.
  if (out.budget.bytes > merged.maxPageModelBytes) {
    out.budget.truncated = true;
  }
  return out;
}

/**
 * Rough serialised size. Exact JSON would be wasted work on every perceive; the
 * budget only needs to know "is this over the line".
 *
 * @param {any} value
 * @returns {number}
 */
export function estimateBytes(value) {
  try {
    return JSON.stringify(value)?.length ?? 0;
  } catch {
    return 0;
  }
}
