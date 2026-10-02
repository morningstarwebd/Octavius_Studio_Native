// `actions/drag.mjs` - pointer drag with interpolation (C20).
//
// A drag is the one interaction that cannot be expressed as a click: the page
// tracks `pointermove` between `pointerdown` and `pointerup`, and a synthetic
// down-then-up at the destination is received as a click, not a drag. Every
// drag-and-drop library on the web depends on that movement.
//
// So the pointer genuinely travels: `pointerdown` at the source, N interpolated
// `pointermove`s, `pointerup` at the target. The interpolation is not cosmetic.
// A single jump move is often discarded outright by drop targets that require a
// minimum travel distance to arm, and a real user's hand never teleports.
//
// Both endpoints are resolved and page-state-checked BEFORE anything is
// dispatched. Dragging from a source that has since been replaced is how a file
// gets dropped on the wrong target and the agent has no idea.

import { locate, moveCursor } from "./act.mjs";

/** The default number of interpolated moves. */
export const DEFAULT_STEPS = 24;

/** Below this, a drop target may not arm. */
const MIN_TRAVEL_PX = 4;

/**
 * @typedef {object} DragContext
 * @property {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @property {string} sessionId
 * @property {(backendNodeId: number) => Promise<{x: number, y: number, width: number, height: number} | null>} readBox
 * @property {(x: number, y: number) => Promise<boolean>} [isInViewport]
 */

/**
 * @typedef {object} DragResult
 * @property {true} ok
 * @property {string} action
 * @property {{from: {x: number, y: number}, to: {x: number, y: number}, steps: number}} path
 */

/**
 * @param {string} code
 * @param {string} message
 * @returns {Error}
 */
function coded(code, message) {
  const error = new Error(message);
  /** @type {any} */ (error).code = code;
  return error;
}

/**
 * @param {{x: number, y: number, width: number, height: number}} box
 * @returns {{x: number, y: number}}
 */
function centreOf(box) {
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/**
 * The interpolated path from `from` to `to`.
 *
 * Exported so the shape can be asserted directly: the first point is the source,
 * the last is the target, and there are exactly `steps` moves between the two
 * button events.
 *
 * @param {{x: number, y: number}} from
 * @param {{x: number, y: number}} to
 * @param {number} steps
 * @returns {{x: number, y: number}[]}
 */
export function cursorPathFor(from, to, steps = DEFAULT_STEPS) {
  const count = Math.max(2, Math.trunc(steps));
  /** @type {{x: number, y: number}[]} */
  const path = [];
  for (let i = 1; i <= count; i += 1) {
    const t = i / count;
    path.push({
      x: from.x + (to.x - from.x) * t,
      y: from.y + (to.y - from.y) * t,
    });
  }
  // Guarantee the final point is exactly the target rather than a float artefact
  // of the interpolation: some drop targets hit-test on integer equality.
  path[path.length - 1] = { x: to.x, y: to.y };
  return path;
}

/**
 * Drag from one element to another with a real, travelled pointer.
 *
 * @param {DragContext} ctx
 * @param {number} sourceId already resolved and page-state-checked by C17
 * @param {number} targetId already resolved and page-state-checked by C17
 * @param {{steps?: number, button?: string}} [options]
 * @returns {Promise<DragResult>}
 */
export async function dragTo(ctx, sourceId, targetId, options = {}) {
  const steps = options.steps ?? DEFAULT_STEPS;
  const button = options.button ?? "left";

  // Both boxes are read up front. A target that has not finished laying out when
  // the drag begins is the classic `DRAG_TARGET_LOST`.
  const sourceBox = await ctx.readBox(sourceId);
  if (!sourceBox) throw coded("ELEMENT_NOT_FOUND", `The drag source ${sourceId} has no box.`);
  const targetBox = await ctx.readBox(targetId);
  if (!targetBox) throw coded("ELEMENT_NOT_FOUND", `The drag target ${targetId} has no box.`);

  const from = centreOf(sourceBox);
  const to = centreOf(targetBox);

  if (Math.hypot(to.x - from.x, to.y - from.y) < MIN_TRAVEL_PX) {
    throw coded(
      "DRAG_TARGET_LOST",
      `The source and target are ${Math.hypot(to.x - from.x, to.y - from.y).toFixed(1)}px apart, ` +
        "which is too little for a drop target to recognise as a drag rather than a click.",
    );
  }

  // Refuse to start a drag that would drag off-screen. The moves would be
  // dispatched into the void and the drop would silently fail.
  if (ctx.isInViewport && !(await ctx.isInViewport(to.x, to.y))) {
    throw coded(
      "DRAG_TARGET_LOST",
      "The drop target is outside the viewport. Scroll it into view before dragging.",
    );
  }

  await moveCursor(/** @type {any} */ (ctx), from.x, from.y);

  /** @type {any[]} */
  const dispatched = [];
  await ctx.send("Input.dispatchMouseEvent", {
    type: "mousePressed",
    x: from.x,
    y: from.y,
    button,
    buttons: 1,
    clickCount: 1,
  }, ctx.sessionId);
  dispatched.push("mousePressed");

  for (const point of cursorPathFor(from, to, steps)) {
    await ctx.send("Input.dispatchMouseEvent", {
      type: "mouseMoved",
      x: point.x,
      y: point.y,
      button,
      buttons: 1,
    }, ctx.sessionId);
  }
  dispatched.push(`mouseMoved x${steps}`);

  await ctx.send("Input.dispatchMouseEvent", {
    type: "mouseReleased",
    x: to.x,
    y: to.y,
    button,
    buttons: 0,
    clickCount: 1,
  }, ctx.sessionId);
  dispatched.push("mouseReleased");

  return { ok: true, action: "drag", path: { from, to, steps } };
}

export { locate };
