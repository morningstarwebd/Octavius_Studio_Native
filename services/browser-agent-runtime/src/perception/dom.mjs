// DOM attribute capture — the supplement to the AX tree.
//
// §17: the accessibility tree alone misses sites with poor semantics. A `<div>`
// with a click handler and no `role` is invisible to it; a `<div role="button">`
// is visible but tells you nothing about where it goes. This module fills both
// gaps from the DOM, and it is where `href` comes from — the AX tree often has
// the name but not the destination.
//
// **This module is read-only.** That is the whole point. `observe.mjs` used to
// write `data-octavius-ref` onto 160 live nodes on every call (D3), which meant
// perception perturbed the environment it was measuring, and a page could behave
// differently under the agent than under the human. Nothing here writes. There
// is no `setAttribute` in this file, and `test/perception-*.test.mjs` asserts it.
//
// One `DOM.getDocument(depth: -1)` per perceive, then a single pass. `pierce:
// false` deliberately: cross-origin iframe *contents* are not available and
// pretending otherwise would be worse than reporting a `WEBAREA` (§56).

/**
 * @typedef {object} DomAttributes
 * @property {string} [tag]
 * @property {string} [href]
 * @property {string} [resolvedHref]
 * @property {string} [src]
 * @property {string} [type]
 * @property {string} [name]
 * @property {string} [id]
 * @property {string} [className] truncated
 * @property {string} [alt]
 * @property {string} [title]
 * @property {string} [ariaLabel]
 * @property {string} [role] explicit `role=` attribute, if any
 * @property {string} [autocomplete]
 * @property {boolean} [contentEditable]
 * @property {boolean} [hasDownload]
 * @property {Record<string, string>} aria the `aria-*` attributes
 * @property {Record<string, string>} data the `data-*` attributes (bounded)
 * @property {string} [frameId]
 * @property {boolean} [isPasswordField]
 */

/** `class` is truncated: it is a fingerprint aid, not a selector source. */
export const MAX_CLASS_CHARS = 120;

/** `data-*` keys are bounded so a page cannot flood the model. */
export const MAX_DATA_ATTRIBUTES = 12;

const DATA_PREFIX = "data-";

/**
 * Capture the attributes of the given backend nodes, keyed by backend node id.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {number[]} backendNodeIds
 * @returns {Promise<Map<number, DomAttributes>>}
 */
export async function captureDomAttributes(send, sessionId, backendNodeIds) {
  /** @type {Map<number, DomAttributes>} */
  const out = new Map();
  const wanted = new Set((backendNodeIds ?? []).map(Number));
  if (!wanted.size) return out;

  const { root } = /** @type {{root: any}} */ (await send("DOM.getDocument", { depth: -1, pierce: false }, sessionId));
  if (!root?.nodeId) return out;

  /**
   * Depth-first walk, collecting only the nodes we were asked about.
   * @param {any} node
   * @param {string | undefined} frameId
   */
  const walk = (node, frameId) => {
    if (!node || typeof node.nodeId !== "number") return;
    const nodeFrame = typeof node.frameId === "string" ? node.frameId : frameId;

    if (wanted.has(node.backendNodeId)) {
      const attributes = readAttributes(node, nodeFrame);
      if (attributes) out.set(Number(node.backendNodeId), attributes);
    }
    for (const child of Array.isArray(node.children) ? node.children : []) {
      walk(child, nodeFrame);
    }
    // `contentDocument` is how a same-origin iframe's children are reached.
    // Cross-origin frames have none, which is exactly the §56 case we report
    // rather than guess at.
    if (node.contentDocument) walk(node.contentDocument, nodeFrame);
  };

  walk(root, undefined);
  return out;
}

/**
 * @param {any} node
 * @param {string | undefined} frameId
 * @returns {DomAttributes | null}
 */
function readAttributes(node, frameId) {
  const attributes = node.attributes;
  if (!Array.isArray(attributes)) return null;

  /** @type {Record<string, string>} */
  const flat = {};
  for (let i = 0; i + 1 < attributes.length; i += 2) {
    flat[String(attributes[i]).toLowerCase()] = String(attributes[i + 1]);
  }

  /** @type {Record<string, string>} */
  const aria = {};
  /** @type {Record<string, string>} */
  const data = {};
  for (const [key, value] of Object.entries(flat)) {
    if (key.startsWith("aria-")) aria[key.slice(5)] = value;
    else if (key.startsWith(DATA_PREFIX) && Object.keys(data).length < MAX_DATA_ATTRIBUTES) {
      data[key.slice(DATA_PREFIX.length)] = value;
    }
  }

  const type = flat["type"]?.toLowerCase();
  return {
    tag: node.nodeName ? String(node.nodeName).toLowerCase() : undefined,
    href: flat["href"],
    // `DOM.resolveNode` is deliberately NOT called: it is one round-trip per
    // element. The AX name plus the raw href is enough for the model, and
    // §3.3 keeps L2 at three CDP calls.
    src: flat["src"],
    type,
    name: flat["name"],
    id: flat["id"],
    className: flat["class"]?.slice(0, MAX_CLASS_CHARS),
    alt: flat["alt"],
    title: flat["title"],
    ariaLabel: flat["aria-label"],
    role: flat["role"],
    autocomplete: flat["autocomplete"]?.toLowerCase(),
    contentEditable: flat["contenteditable"] === "" || flat["contenteditable"] === "true",
    hasDownload: "download" in flat || flat["role"] === "button" ? "download" in flat : false,
    aria,
    data,
    frameId,
    // Recorded so `normalize.mjs` can classify a credential without a second
    // round-trip. The VALUE is never read here or anywhere else.
    isPasswordField: type === "password",
  };
}
