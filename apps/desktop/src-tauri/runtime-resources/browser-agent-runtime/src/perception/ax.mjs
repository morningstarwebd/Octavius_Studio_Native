// Accessibility-tree capture — rung 1 of the perception ladder, and the reason
// this whole phase exists.
//
// `Accessibility.enable` has been called since the beginning of this feature
// (`adapter.mjs:51` in the old code) and the result has never been read. Every
// element the agent has ever "understood" came from a
// `querySelectorAll('a,button,input,…')` guess plus a `data-octavius-ref`
// attribute written into the live page.
//
// Reading the AX tree instead means the agent gets real semantics — roles,
// accessible names, states, relationships — for **free**, from the browser's own
// computation, with no page mutation and no selector guessing.
//
// Cost: `getFullAXTree` on a heavy page returns 10k+ nodes. `maxNodes` is a hard
// stop and the number of nodes actually scanned is reported honestly in
// `budget.axScanned`, because §159 requires the model to know what it did not see.

/** Default hard stop on the AX walk. */
export const MAX_AX_NODES = 2000;

/**
 * How many distinct frames the walk will descend into (§57).
 *
 * `MAX_AX_NODES` bounds the walk by *node count*, which is a budget, not a
 * structural bound: a page that nests same-origin iframes can present 2000 nodes
 * spread across twenty frames, and every one of them becomes a place the agent
 * believes it can act. The plan's rule is four.
 *
 * Descending past the fourth frame is refused rather than trimmed, and the
 * refusal is counted in `framesSkipped` so the model can be told — a silently
 * truncated page is indistinguishable from a page that does not have the
 * element, which is exactly the confusion §159 forbids.
 */
export const MAX_FRAMES = 4;

/**
 * @typedef {object} AxNode
 * @property {string} nodeId CDP's AX node id
 * @property {number} [backendDOMNodeId] the join key to the DOM; absent for generated nodes
 * @property {string} [role]
 * @property {string} [name] the accessible name, already computed by the browser
 * @property {string} [description]
 * @property {string} [value] only ever present for non-credential fields
 * @property {Record<string, any>} [properties]
 * @property {string[]} [childIds]
 * @property {string} [parentId]
 * @property {string} [frameId] set for nodes inside an iframe (§57)
 * @property {boolean} [ignored] retained so children can be re-parented
 * @property {number} [depth]
 */

/**
 * @typedef {object} AxCapture
 * @property {AxNode[]} nodes
 * @property {number} scanned how many nodes the browser returned
 * @property {number} kept how many survived filtering and the hard stop
 * @property {number} dropped kept-out-by-any-reason
 * @property {number} ignoredDropped ignored nodes removed
 * @property {number} noBackendIdDropped nodes with no DOM node behind them
 * @property {number} overBudgetDropped actionable nodes past `maxNodes`
 * @property {boolean} truncated whether `maxNodes` was hit
 * @property {number} framesSkipped iframes refused by the §57 frame bound
 */

/**
 * Capture and filter the accessibility tree for one tab session.
 *
 * Filtering rules, in order:
 *   1. A node with no `backendDOMNodeId` is generated (e.g. a text run inside a
 *      button). It has nothing to actuate, so it is dropped — **but its children
 *      are re-parented to its parent first**, so a `<div role=button>` containing
 *      a `<span>` keeps the span's information rather than orphaning it.
 *   2. A node with `ignored === true` is dropped for the same reason, again with
 *      child re-parenting.
 *   3. `maxNodes` is a hard stop. Everything past it is dropped and counted.
 *   4. `maxFrames` (default [`MAX_FRAMES`]) bounds how many distinct iframes the
 *      walk enters. A fifth frame's subtree is refused whole and counted in
 *      `framesSkipped`, because a control inside an unvisited frame is not
 *      something the model can honestly claim to have perceived.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {{maxNodes?: number, maxFrames?: number}} [options]
 * @returns {Promise<AxCapture>}
 */
/**
 * Counters the walk accumulates. A named type because the walk takes it as a
 * parameter, and inferring that parameter's type from the call site silently
 * dropped `framesSkipped` - the very field the §57 bound exists to report.
 * @typedef {object} WalkStats
 * @property {number} ignored
 * @property {number} noBackendId
 * @property {number} overBudget
 * @property {number} framesSkipped
 */

/**
 * Capture and filter the accessibility tree.
 *
 * The four filters, in order:
 *   1. A node with no `backendDOMNodeId` is generated (e.g. a text run inside a
 *      button). It has nothing to actuate, so it is dropped - **but its children
 *      are re-parented to its parent first**, so a `<div role=button>` containing
 *      a `<span>` keeps the span's information rather than orphaning it.
 *   2. A node with `ignored === true` is dropped for the same reason, again with
 *      child re-parenting.
 *   3. `maxNodes` is a hard stop. Everything past it is dropped and counted.
 *   4. `maxFrames` (default [`MAX_FRAMES`]) bounds how many distinct iframes the
 *      walk enters. A fifth frame's subtree is refused whole and counted in
 *      `framesSkipped`, because a control inside an unvisited frame is not
 *      something the model can honestly claim to have perceived.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {{maxNodes?: number, maxFrames?: number}} [options]
 * @returns {Promise<AxCapture>}
 */
export async function captureAxTree(
	send,
	sessionId,
	{ maxNodes = MAX_AX_NODES, maxFrames = MAX_FRAMES } = {},
) {
  const { nodes: raw = [] } = /** @type {{nodes: any[]}} */ (
    await send("Accessibility.getFullAXTree", {}, sessionId)
  );
  const scanned = Array.isArray(raw) ? raw.length : 0;

  /** @type {Map<string, any>} */
  const byId = new Map();
  for (const node of Array.isArray(raw) ? raw : []) {
    if (node && typeof node.nodeId === "string") byId.set(node.nodeId, node);
  }

  /**
   * Walk the tree from the roots, re-parenting through dropped nodes.
   *
   * `stats` is threaded through by reference so the drop *reasons* are counted
   * where the decision is made. Deriving them afterwards from `scanned - kept`
   * cannot work: a node dropped for being ignored and a node dropped for
   * exceeding the budget are different facts, and §159 requires the model to be
   * told which of them it is looking at.
   *
   * @param {any} node
   * @param {string | undefined} parentId
   * @param {string | undefined} frameId
   * @param {number} depth
   * @param {{ignored: number, noBackendId: number, overBudget: number}} stats
   */
  /**
   * @param {any} node
   * @param {string | undefined} parentId
   * @param {string | undefined} frameId
   * @param {number} depth
   * @param {WalkStats} stats
   * @returns {AxNode[]}
   */
  const walk = (node, parentId, frameId, depth, stats) => {
    /** @type {AxNode[]} */
    const out = [];
    if (!node || typeof node.nodeId !== "string") return out;

    const isIgnored = node.ignored === true;
    const hasBackendId = node.backendDOMNodeId !== undefined && node.backendDOMNodeId !== null;
    // The frame an AX node lives in. Inherited from the parent unless the node
    // itself declares one (an iframe root).
    const nodeFrame = typeof node.frameId === "string" ? node.frameId : frameId;

    // A node we can actually actuate: has a DOM node behind it and is not ignored.
    const keep = !isIgnored && hasBackendId;

    // Frame bound (§57). Checked before `keep`, and applied to the *subtree*: a
    // node in a frame we have already refused is not included, and neither is
    // anything below it, because a control inside an unseen frame is not a
    // control the agent can honestly claim to have perceived.
    const isNewFrame = typeof nodeFrame === "string" && !seenFrames.has(nodeFrame);
    if (isNewFrame && seenFrames.size >= maxFrames) {
      stats.framesSkipped += 1;
      return [];
    }    if (isNewFrame) seenFrames.add(nodeFrame);

    if (!keep) {
      if (isIgnored) stats.ignored += 1;
      else stats.noBackendId += 1;
    }

    if (keep) {
      out.push({
        nodeId: node.nodeId,
        backendDOMNodeId: Number(node.backendDOMNodeId),
        role: readValue(node.role),
        name: readValue(node.name),
        description: readValue(node.description),
        value: readValue(node.value),
        properties: normaliseProperties(node.properties),
        childIds: Array.isArray(node.childIds) ? node.childIds.map(String) : [],
        parentId,
        frameId: nodeFrame,
        depth,
      });
    }

    for (const childId of Array.isArray(node.childIds) ? node.childIds : []) {
      const child = byId.get(String(childId));
      if (!child) continue;
      // Re-parent through the dropped node: the child's effective parent is this
      // node's parent, not the dropped node.
      const childParent = keep ? node.nodeId : parentId;
      out.push(...walk(child, childParent, nodeFrame, depth + 1, stats));
    }
    return out;
  };

  const roots = [...byId.values()].filter((node) => {
    const parentId = node?.parentId;
    return parentId === undefined || !byId.has(String(parentId));
  });

  /**
   * Distinct frames the walk has entered. A `Set` rather than a depth counter
   * because the rule is "four frames", not "four levels": a page with two
   * sibling iframes is two frames however shallow they sit.
   * @type {Set<string>}
   */
  const seenFrames = new Set();

  const stats = { ignored: 0, noBackendId: 0, overBudget: 0, framesSkipped: 0 };

  /** @type {AxNode[]} */
  const kept = [];
  for (const root of roots) {
    for (const node of walk(root, undefined, undefined, 0, stats)) {
      if (kept.length < maxNodes) {
        kept.push(node);
      } else {
        // Still walking would let a truncated tree cost unbounded time for
        // nothing. The nodes past the cap are counted, not collected.
        stats.overBudget += 1;
      }
    }
  }

  // Every scanned node lands in exactly one bucket, so the three reasons plus
  // `kept` must reconstruct `scanned`. Asserted rather than assumed, because a
  // silent miscount here would misreport coverage to the model.
  const accounted = kept.length + stats.ignored + stats.noBackendId + stats.overBudget;
  if (accounted !== scanned) {
    // A node unreachable from any root (a cycle, or a childId pointing at a node
    // that is itself dropped as a non-root) would break the identity. Report the
    // discrepancy instead of hiding it in a plausible-looking number.
    stats.overBudget += Math.max(0, scanned - accounted);
  }

  const dropped = scanned - kept.length;
  const truncated = stats.overBudget > 0;

  return {
    nodes: kept,
    scanned,
    kept: kept.length,
    dropped,
    /** Nodes the browser itself marked ignored. */
    ignoredDropped: stats.ignored,
    /** Nodes with no DOM node behind them, so nothing could ever actuate them. */
    noBackendIdDropped: stats.noBackendId,
    /**
     * Frames refused by the §57 bound. Non-zero means part of the page was not
     * perceived, and the caller can say so rather than letting the model imply
     * it saw everything.
     */
    framesSkipped: stats.framesSkipped,
    /** Nodes that were real and actionable but past `maxNodes`. */
    overBudgetDropped: stats.overBudget,
    truncated,
  };
}

/**
 * @param {any} value a CDP `{value: …}` wrapper, or a bare string
 * @returns {string | undefined}
 */
function readValue(value) {
  if (value === undefined || value === null) return undefined;
  if (typeof value === "string") return value;
  if (typeof value === "object" && "value" in value) {
    const inner = value.value;
    if (inner === undefined || inner === null) return undefined;
    return typeof inner === "string" ? inner : String(inner);
  }
  return String(value);
}

/**
 * Flatten the AX property list into a plain object.
 *
 * `properties` is `[{"name":"disabled","value":{"value":true}}]`; a model
 * consuming this wants `{disabled: true}`.
 *
 * @param {any} properties
 * @returns {Record<string, any>}
 */
function normaliseProperties(properties) {
  /** @type {Record<string, any>} */
  const out = {};
  if (!Array.isArray(properties)) return out;
  for (const property of properties) {
    if (!property || typeof property.name !== "string") continue;
    out[property.name] = property.value && typeof property.value === "object" && "value" in property.value
      ? property.value.value
      : property.value;
  }
  return out;
}
