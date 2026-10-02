// Geometry capture — "meaning AND physical location", with zero JS injection.
//
// §21/§122: geometry is *supporting* information, not the primary signal. Its
// job is to answer three questions the AX tree cannot: is this element on
// screen, where on screen, and how big is it.
//
// Implementation note that matters: this uses `DOM.getBoxModel`, never
// `getBoundingClientRect` via `Runtime.evaluate`. That is a deliberate choice,
// not an accident:
//   * no page-side script runs, so perception stays non-perturbing (D3);
//   * no polling loop of injected rects;
//   * `backendNodeId` is the same join key the AX tree already gave us, so no
//     second addressing scheme.
//
// The units are **CSS pixels, viewport-relative**. Converting to physical
// screen pixels is Phase 8's job (`GetDpiForWindow`) and must not be guessed at
// here — a wrong conversion means every click lands wrong on a scaled display.

/** `getBoxModel` round-trips per batch. 64 is well inside a single frame budget. */
export const DEFAULT_BATCH_SIZE = 64;

/**
 * @typedef {object} Box
 * @property {number} x
 * @property {number} y
 * @property {number} width
 * @property {number} height
 * @property {number} centerX
 * @property {number} centerY
 * @property {boolean} visible false for a zero-area or absent box
 * @property {boolean} offscreen true when the quad lies outside the viewport
 * @property {boolean} oversized true when the quad is far larger than the viewport
 */

/**
 * Capture axis-aligned boxes for the given backend nodes.
 *
 * A node whose `backendNodeId` has gone stale makes CDP raise, not return. That
 * is a normal race — a framework re-rendered between the AX capture and this
 * call — so the element is **dropped, not fatal**. Failing the whole perceive
 * because one node moved would be a self-inflicted flake on exactly the dynamic
 * sites this engine exists to handle.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {number[]} backendNodeIds
 * @param {{batch?: number, viewport?: {width: number, height: number}}} [options]
 * @returns {Promise<Map<number, Box>>}
 */
export async function captureGeometry(send, sessionId, backendNodeIds, options = {}) {
  const { batch = DEFAULT_BATCH_SIZE, viewport } = options;
  /** @type {Map<number, Box>} */
  const out = new Map();
  const ids = (backendNodeIds ?? []).map(Number).filter((id) => Number.isFinite(id));
  if (!ids.length) return out;

  for (let offset = 0; offset < ids.length; offset += batch) {
    const slice = ids.slice(offset, offset + batch);
    const results = await Promise.all(
      slice.map(async (backendNodeId) => {
        try {
          const response = await send("DOM.getBoxModel", { backendNodeId }, sessionId);
          return { backendNodeId, model: response?.model };
        } catch {
          // Stale node. Dropped on purpose — see the doc comment.
          return { backendNodeId, model: undefined };
        }
      }),
    );
    for (const { backendNodeId, model } of results) {
      if (!model) continue;
      const box = boxFromModel(model, viewport);
      if (box) out.set(backendNodeId, box);
    }
  }
  return out;
}

/**
 * Turn a CDP box model into an axis-aligned viewport-relative rect.
 *
 * `model.content` is an 8-point quad `[x1,y1, x2,y2, x3,y3, x4,y4]`. The content
 * quad is used rather than `border`: the border includes outlines and focus
 * rings, which makes the centre point land slightly off the thing being clicked.
 *
 * @param {any} model
 * @param {{width: number, height: number}} [viewport] omit when the caller has
 *   no viewport; `oversized` then falls back to a fixed conservative area
 * @returns {Box | null}
 */
export function boxFromModel(model, viewport) {
  const quad = model?.content;
  if (!Array.isArray(quad) || quad.length < 8) return null;
  const xs = [];
  const ys = [];
  for (let i = 0; i < quad.length; i += 2) {
    const x = Number(quad[i]);
    const y = Number(quad[i + 1]);
    if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
    xs.push(x);
    ys.push(y);
  }
  const left = Math.min(...xs);
  const right = Math.max(...xs);
  const top = Math.min(...ys);
  const bottom = Math.max(...ys);
  const width = right - left;
  const height = bottom - top;

  // A zero-area quad means `display:none`, `visibility:hidden`, or a collapsed
  // element. Reporting it as present-but-tiny would invite a click on nothing.
  if (width <= 0 || height <= 0) return null;

  const offscreen = viewport
    ? bottom < 0 || right < 0 || top > viewport.height || left > viewport.width
    : false;
  const oversized = viewport ? width > viewport.width * 2 || height > viewport.height * 2 : false;

  return {
    x: left,
    y: top,
    width,
    height,
    centerX: left + width / 2,
    centerY: top + height / 2,
    visible: !offscreen,
    offscreen,
    oversized,
  };
}

/**
 * Ask the browser to scroll a node into view.
 *
 * Used by the action layer, not by perception: scrolling changes what the human
 * sees, so it must happen as part of an *action* and be visible in the activity
 * feed, never silently inside a read.
 *
 * @param {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @param {string} sessionId
 * @param {number} backendNodeId
 * @returns {Promise<boolean>} whether the node was still there
 */
export async function scrollIntoViewIfNeeded(send, sessionId, backendNodeId) {
  try {
    await send("DOM.scrollIntoViewIfNeeded", { backendNodeId }, sessionId);
    return true;
  } catch {
    return false;
  }
}
