// State-scoped stable refs with fingerprint-based re-acquisition.
//
// §0.C is the naming contract: *state-scoped stable refs with fingerprint-based
// re-acquisition*. The older name for this is withdrawn, because it implies the
// ref is derived from the content and would therefore survive a page-state
// change. It does not. It dies wholesale on every page-state bump.
//
// The withdrawn term is deliberately not spelled out here, and the C43 contract
// test asserts it appears in no source comment anywhere. A comment explaining
// that a word is banned is the one place the word is guaranteed to survive a
// search for it, which is how a terminology lock quietly stops holding.
//
// The three properties this file exists to provide:
//
//   1. **Stable within a page state.** Perceiving an unchanged page twice
//      returns the *same* refs, so the diff is empty instead of a 200-element
//      storm. This is what makes "the second one" (§41, §61) reliable.
//   2. **Died across a page state.** A ref is keyed by `(tabId, pageStateId)`.
//      After a navigation the whole map is gone, and a submission carrying an old
//      `pageStateId` is a hard `STALE_PAGE` rather than a click on whatever now
//      occupies that position.
//   3. **Recoverable after a soft re-render.** `backendNodeId` dies when React
//      replaces a node, but the *thing the user sees* did not change. So
//      `fingerprint` — a stable digest of role + name + action set — lets
//      `rebase` find the new node and hand the model a fresh ref. That is the
//      difference between "stale" and "moved".

/**
 * @typedef {object} RefRecord
 * @property {string} ref the model-visible handle, e.g. `"e17"`
 * @property {string} tabId
 * @property {string} pageStateId
 * @property {number} backendNodeId the real join key to the DOM
 * @property {string} [role]
 * @property {string} [name]
 * @property {string} fingerprint identity for diff + re-acquisition
 * @property {string[]} actions
 * @property {string} [frameId]
 * @property {"high" | "medium" | "low"} confidence
 * @property {string} [credential] the C14 credential class, carried so the action layer never re-derives it
 */

/** Longest accessible name that contributes to a fingerprint. */
export const MAX_FINGERPRINT_NAME = 160;

/**
 * Normalise an accessible name for fingerprinting.
 *
 * Case, internal whitespace runs, and trailing punctuation are noise for
 * identity purposes: a button labelled `"  Sign   In "` and one labelled
 * `"sign in"` are the same control.
 *
 * @param {unknown} name
 * @returns {string}
 */
export function normName(name) {
  return String(name ?? "")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, MAX_FINGERPRINT_NAME);
}

/**
 * The identity digest for an element.
 *
 * Sorted actions, so `["type","clear"]` and `["clear","type"]` fingerprint
 * identically — the order is an implementation detail, not part of the identity.
 *
 * @param {{role?: string, name?: string, actions?: string[]}} element
 * @returns {string}
 */
export function fingerprintOf({ role, name, actions }) {
  const parts = [String(role ?? "").toLowerCase(), normName(name)];
  parts.push([...(actions ?? [])].map((a) => String(a).toLowerCase()).sort().join("+"));
  return parts.join("|");
}

/**
 * A registry of state-scoped refs.
 *
 * @returns {{
 *   get: (input: {tabId: string, pageStateId: string, backendNodeId: number, fingerprint: string, role?: string, name?: string, actions?: string[], frameId?: string, confidence?: "high" | "medium" | "low", credential?: string}) => RefRecord,
 *   lookup: (tabId: string, pageStateId: string, backendNodeId: number) => RefRecord | undefined,
 *   byRef: (tabId: string, pageStateId: string, ref: string) => RefRecord | undefined,
 *   byFingerprint: (tabId: string, pageStateId: string, fingerprint: string) => RefRecord | undefined,
 *   invalidate: (tabId: string, pageStateId: string) => void,
 *   invalidateTab: (tabId: string) => void,
 *   all: (tabId: string, pageStateId: string) => RefRecord[],
 *   rebase: (tabId: string, pageStateId: string, oldRecord: RefRecord, next: {backendNodeId: number, confidence?: "high" | "medium" | "low"}) => RefRecord | null,
 *   size: () => number,
 *   states: () => string[],
 * }}
 */
export function createRefRegistry() {
  /** @type {Map<string, Map<number, RefRecord>>} `${tabId}:${pageStateId}` -> backendNodeId -> record */
  const byState = new Map();
  /** @type {Map<string, Map<string, RefRecord>>} same key -> ref -> record */
  const byRefIndex = new Map();
  /** Monotonic per-state counter, base36, so refs read as `e0`, `e17`, `e1a`. */
  let counter = 0;
  /** @type {Map<string, number>} stateKey -> the counter's value when it started */
  const counters = new Map();

  /**
   * @param {string} tabId
   * @param {string} pageStateId
   * @returns {string}
   */
  const key = (tabId, pageStateId) => `${tabId}:${pageStateId}`;

  /**
   * @param {string} stateKey
   * @returns {Map<number, RefRecord>}
   */
  const ensure = (stateKey) => {
    let map = byState.get(stateKey);
    if (!map) {
      map = new Map();
      byState.set(stateKey, map);
      byRefIndex.set(stateKey, new Map());
      counters.set(stateKey, counter);
    }
    return map;
  };

  return {
    get({ tabId, pageStateId, backendNodeId, fingerprint, role, name, actions, frameId, confidence, credential }) {
      const stateKey = key(tabId, pageStateId);
      const map = ensure(stateKey);
      const existing = map.get(Number(backendNodeId));
      // The bijection is by `backendNodeId`, so a second perceive of an
      // unchanged page hands back the identical ref. This single line is what
      // turns D3's 200-added/200-removed storm into an empty diff.
      if (existing) {
        // Refresh the mutable presentation fields, keep the ref and identity.
        if (fingerprint) existing.fingerprint = fingerprint;
        if (role !== undefined) existing.role = role;
        if (name !== undefined) existing.name = name;
        if (actions) existing.actions = actions;
        if (frameId !== undefined) existing.frameId = frameId;
        if (confidence) existing.confidence = confidence;
        return existing;
      }
      /** @type {RefRecord} */
      const record = {
        ref: `e${(counter++).toString(36)}`,
        tabId,
        pageStateId,
        backendNodeId: Number(backendNodeId),
        role,
        name,
        fingerprint: fingerprint ?? "",
        actions: actions ?? [],
        frameId,
        confidence: confidence ?? "high",
    credential,
      };
      map.set(record.backendNodeId, record);
      byRefIndex.get(stateKey)?.set(record.ref, record);
      return record;
    },

    lookup(tabId, pageStateId, backendNodeId) {
      return byState.get(key(tabId, pageStateId))?.get(Number(backendNodeId));
    },

    byRef(tabId, pageStateId, ref) {
      return byRefIndex.get(key(tabId, pageStateId))?.get(String(ref));
    },

    byFingerprint(tabId, pageStateId, fingerprint) {
      if (!fingerprint) return undefined;
      for (const record of byState.get(key(tabId, pageStateId))?.values() ?? []) {
        if (record.fingerprint === fingerprint) return record;
      }
      return undefined;
    },

    /** Every ref for a page state dies together. This is the §5.2 boundary. */
    invalidate(tabId, pageStateId) {
      const stateKey = key(tabId, pageStateId);
      byState.delete(stateKey);
      byRefIndex.delete(stateKey);
      counters.delete(stateKey);
    },

    invalidateTab(tabId) {
      for (const stateKey of [...byState.keys()]) {
        if (stateKey.startsWith(`${tabId}:`)) {
          byState.delete(stateKey);
          byRefIndex.delete(stateKey);
          counters.delete(stateKey);
        }
      }
    },

    all(tabId, pageStateId) {
      return [...(byState.get(key(tabId, pageStateId))?.values() ?? [])];
    },

    /**
     * Move a ref onto a new `backendNodeId` after a soft re-render.
     *
     * The model-visible ref is **preserved**, because from the model's point of
     * view the thing did not change — only React's node object did. Returning a
     * new ref would make the model re-learn an element it already knows.
     *
     * @returns {RefRecord | null} null when the old ref is not in this state
     */
    rebase(tabId, pageStateId, oldRecord, next) {
      const stateKey = key(tabId, pageStateId);
      const map = byState.get(stateKey);
      if (!map) return null;
      const current = map.get(oldRecord.backendNodeId);
      if (!current) return null;
      // The slot the node used to occupy must be free, or we would silently
      // orphan another element.
      if (map.has(next.backendNodeId)) return null;
      map.delete(oldRecord.backendNodeId);
      const rebased = {
        ...current,
        backendNodeId: Number(next.backendNodeId),
        confidence: next.confidence ?? current.confidence,
      };
      map.set(rebased.backendNodeId, rebased);
      return rebased;
    },

    size() {
      let total = 0;
      for (const map of byState.values()) total += map.size;
      return total;
    },

    states() {
      return [...byState.keys()];
    },
  };
}
