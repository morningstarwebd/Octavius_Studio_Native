// `actions/act.mjs` - real CDP input (C18, §5.5).
//
// Everything here replaces DOM-scripted actuation. The superseded code did:
//
//     Runtime.evaluate(`document.querySelector('[data-octavius-ref="e3"]').click()`)
//     Runtime.evaluate(`... set value via the native setter, dispatch input/change ...`)
//
// which is not a user interaction. It cannot be seen, it does not move the
// cursor, it bypasses every `pointer-events` / overlay / z-order check the real
// user is subject to, and — worst — it works on elements a human could not click
// at all. §74 wants a visible cursor; §5.7 wants a real cursor path. Neither is
// achievable by asking the page to click itself.
//
// The sequence for a click is fixed and asserted by test, because the ORDER is
// the mechanism:
//
//     scrollIntoViewIfNeeded -> getBoxModel -> centre point
//       -> [Phase 8 SendInput cursor move] -> mouseMoved
//       -> mousePressed -> mouseReleased
//
// `scrollIntoViewIfNeeded` before `getBoxModel` is not tidiness: without it the
// box of an off-screen element is off-screen, and a `mousePressed` at negative
// coordinates clicks whatever is at (0, 0) instead.
//
// `mouseMoved` before `mousePressed` is what makes `:hover` styles, tooltips and
// custom dropdowns open. Skipping it produces clicks that land correctly but
// behave as though the pointer were somewhere else.

import { classifyCredential } from "../perception/normalize.mjs";

/** §5.6 mirrors `chord_policy.rs`. Asserted equal by C21. */
export const PRESS_ALLOWLIST = Object.freeze([
  "Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
  "PageUp", "PageDown", "Home", "End", "Space",
]);

/** §5.6 mirrors `ALLOWED_CHORDS` in `chord_policy.rs`. */
export const CHORD_ALLOWLIST = Object.freeze([
  "Ctrl+A", "Ctrl+C", "Ctrl+X", "Ctrl+V", "Ctrl+Z", "Ctrl+Y", "Ctrl+S",
  "Shift+Tab", "Ctrl+Enter", "Alt+ArrowLeft", "Alt+ArrowRight",
]);

/** §5.6 mirrors `DENIED_BROWSER_CHROME`. Deny-list WINS over the allow-lists. */
export const DENIED_BROWSER_CHROME = Object.freeze([
  "Ctrl+W", "Ctrl+T", "Ctrl+N", "Ctrl+Shift+N", "Ctrl+Shift+T", "Ctrl+L", "F5",
]);

/** CDP's button code for the left mouse button. */
const LEFT_BUTTON = "left";

/** CDP button mask: bit 0 = left, bit 1 = right, bit 2 = middle, bit 4 = back, bit 5 = forward. */
const BUTTON_LEFT_MASK = 1;

/** §5.4: a single scroll is bounded so one call cannot fling the page. */
export const MAX_SCROLL_DELTA = 2000;

/** C18: the hard length bound on injected text. */
export const MAX_TYPE_CHARS = 10_000;

/** @typedef {import("../perception/geometry.mjs").Box} Box */

/**
 * @typedef {object} ActionContext
 * @property {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @property {string} sessionId
 * @property {"os" | "cdp-fallback"} [cursor]
 * @property {(deltaX: number, deltaY: number, x: number, y: number) => Promise<{cursor: "os" | "cdp-fallback", guards?: Record<string, boolean>}>} [sendInputCursor]
 */

/** @typedef {{cursor: "os" | "cdp-fallback", guards?: Record<string, boolean>}} CursorResult */

/**
 * @typedef {object} ActionResult
 * @property {true} ok
 * @property {string} action
 * @property {CursorResult} cursor
 * @property {{x: number, y: number, width: number, height: number}} [box]
 * @property {any[]} [cdp] the methods dispatched, in order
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
 * Normalise a key spec the way `chord_policy.rs::normalise` does: collapse
 * whitespace, fold case. The two lists must agree character for character or
 * the fences disagree, which is the one thing the mirror assertion exists to
 * prevent.
 *
 * @param {string} spec
 * @returns {string}
 */
export function normaliseSpec(spec) {
  return String(spec ?? "").split(/\s+/).filter(Boolean).join(" ").toLowerCase();
}

/**
 * @param {string} spec
 * @returns {boolean}
 */
export function isFunctionKey(spec) {
  return /^f([1-9]|1[0-2])$/.test(normaliseSpec(spec));
}

/**
 * The dispatch decision for a key spec, mirroring `chord_policy.rs::evaluate`
 * including the precedence rule: the deny-list beats the allow-lists, which is
 * why `F5` is refused even though it is a function key.
 *
 * @param {string} spec
 * @returns {{ok: true, modifiers: string[], key: string} | {ok: false, code: "CHORD_DENIED_BROWSER_CHROME" | "KEY_NOT_ALLOWLISTED", message: string}}
 */
export function evaluateKey(spec) {
  const key = normaliseSpec(spec);

  if (DENIED_BROWSER_CHROME.some((denied) => normaliseSpec(denied) === key)) {
    return {
      ok: false,
      code: "CHORD_DENIED_BROWSER_CHROME",
      message:
        `${spec} is a browser-chrome shortcut. It would let the agent escape the page or ` +
        `open an untracked tab. Use browser_new_tab / browser_switch_tab / browser_close_tab, ` +
        `or browser_navigate for the address bar.`,
    };
  }

  const allowed =
    PRESS_ALLOWLIST.some((k) => normaliseSpec(k) === key) ||
    CHORD_ALLOWLIST.some((k) => normaliseSpec(k) === key) ||
    isFunctionKey(key);
  if (!allowed) {
    return {
      ok: false,
      code: "KEY_NOT_ALLOWLISTED",
      message: `${spec} is not in the closed keyboard allow-list. Nothing outside that set is dispatchable.`,
    };
  }

  // Split the chord. `Ctrl+Shift+N` is denied above, so at most one non-arrow
  // modifier combination ever reaches here, but the parse stays general.
  //
  // The parts are canonicalised back to their allow-list spelling rather than
  // used as normalised. CDP matches `key` against DOM `KeyboardEvent.key`, which
  // is `"Enter"` and `"Control"`, not `"enter"` and `"ctrl"` — dispatching the
  // lowercased form produces an event no listener recognises.
  const parts = key.split("+").map((p) => p.trim()).filter(Boolean);
  const modifiers = parts.slice(0, -1).map(canonicalPart);
  const main = canonicalPart(parts[parts.length - 1] ?? "");
  return { ok: true, modifiers, key: main };
}

/**
 * The allow-list spelling for a normalised key or modifier.
 * @param {string} normalised
 * @returns {string}
 */
function canonicalPart(normalised) {
  const all = [...PRESS_ALLOWLIST, ...CHORD_ALLOWLIST, "Alt", "Control", "Meta", "Shift"];
  for (const candidate of all) {
    if (normaliseSpec(candidate) === normalised) return candidate;
  }
  if (isFunctionKey(normalised)) return normalised.toUpperCase();
  // A single printable character is dispatched as the CHARACTER, not its
  // capital. `Ctrl+V` must produce `KeyboardEvent.key === "v"`; sending `"V"`
  // makes the page see Ctrl+Shift+V, which is "paste as plain text" in most
  // editors. The spec is normalised to lower case before it reaches here, which
  // is exactly the value DOM wants.
  return normalised;
}

/**
 * @param {string} modifier
 * @returns {number} CDP modifiers bitmask
 */
function modifierMask(modifier) {
  switch (modifier) {
    case "alt": return 1;
    case "ctrl": return 2;
    case "meta": return 4;
    case "shift": return 8;
    default: return 0;
  }
}

/**
 * @param {string[]} modifiers
 * @returns {number}
 */
export function modifiersToMask(modifiers) {
  return (modifiers ?? []).reduce((mask, m) => mask | modifierMask(m), 0);
}

/**
 * Move the visible cursor, if the ghost-cursor path is available (Phase 8).
 *
 * The CDP `mouseMoved` below is ALWAYS dispatched regardless of this result —
 * the fallback is a contract, not an error path (§5.7). The only value of this
 * is the reported `cursor` field, so the UI can show a persistent
 * `cdp-fallback` badge when a guard is failing.
 *
 * @param {ActionContext} ctx
 * @param {number} x
 * @param {number} y
 * @returns {Promise<CursorResult>}
 */
export async function moveCursor(ctx, x, y) {
  if (!ctx.sendInputCursor) return { cursor: "cdp-fallback", guards: {} };
  try {
    return await ctx.sendInputCursor(0, 0, x, y);
  } catch {
    // A failing cursor guard must never block the action. §5.7: the fallback is
    // automatic and per-action; losing the flourish is the only casualty.
    return { cursor: "cdp-fallback", guards: {} };
  }
}

/**
 * Scroll a node into view and return its box, in that order.
 *
 * @param {ActionContext} ctx
 * @param {number} backendNodeId
 * @returns {Promise<{box: any, centre: {x: number, y: number}} | null>}
 */
export async function locate(ctx, backendNodeId) {
  // Order matters. Without the scroll the box of an off-screen element is
  // off-screen, and a mouse event at negative coordinates lands on whatever
  // happens to occupy the viewport origin instead.
  try {
    await ctx.send("DOM.scrollIntoViewIfNeeded", { backendNodeId }, ctx.sessionId);
  } catch {
    // A node that cannot be scrolled to may still be visible. The box fetch
    // below is the real test, so this is not fatal.
  }
  const model = await ctx.send("DOM.getBoxModel", { backendNodeId }, ctx.sessionId);
  const quad = model?.model?.content;
  if (!Array.isArray(quad) || quad.length < 8) return null;
  const xs = [quad[0], quad[2], quad[4], quad[6]];
  const ys = [quad[1], quad[3], quad[5], quad[7]];
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  const width = Math.max(...xs) - x;
  const height = Math.max(...ys) - y;
  if (!(width > 0) || !(height > 0)) return null;
  return { box: { x, y, width, height }, centre: { x: x + width / 2, y: y + height / 2 } };
}

/**
 * @typedef {object} PointerOptions
 * @property {number} [clickCount]
 * @property {string} [button]
 * @property {string[]} [modifiers] e.g. `["shift"]` for a shift-click
 */

/**
 * The single pointer path every pointer action shares.
 *
 * @param {ActionContext} ctx
 * @param {number} backendNodeId
 * @param {PointerOptions} [options]
 * @returns {Promise<ActionResult>}
 */
export async function pointerAction(ctx, backendNodeId, options = {}) {
  const { clickCount = 1, button = LEFT_BUTTON, modifiers = [] } = options;
  const found = await locate(ctx, backendNodeId);
  if (!found) {
    throw coded(
      "ELEMENT_NOT_OBSCURED",
      `Node ${backendNodeId} has no usable box, so there is nowhere to point. It is hidden, collapsed, or off-screen.`,
    );
  }
  const { box, centre } = found;
  const cursor = await moveCursor(ctx, centre.x, centre.y);
  const modifiersMask = modifiersToMask(modifiers);

  /** @type {any[]} */
  const cdp = ["DOM.scrollIntoViewIfNeeded", "DOM.getBoxModel"];
  await ctx.send("Input.dispatchMouseEvent", {
    type: "mouseMoved",
    x: centre.x,
    y: centre.y,
    button: "none",
    modifiers: modifiersMask,
  }, ctx.sessionId);
  cdp.push("Input.dispatchMouseEvent:mouseMoved");

  // A hover is a move and nothing else. Sending press/release for a "hover"
  // would click things the model only asked to look at.
  if (clickCount === 0) {
    return { ok: true, action: "hover", cursor, box, cdp };
  }

  await ctx.send("Input.dispatchMouseEvent", {
    type: "mousePressed",
    x: centre.x,
    y: centre.y,
    button,
    buttons: BUTTON_LEFT_MASK,
    clickCount,
    modifiers: modifiersMask,
  }, ctx.sessionId);
  cdp.push("Input.dispatchMouseEvent:mousePressed");

  await ctx.send("Input.dispatchMouseEvent", {
    type: "mouseReleased",
    x: centre.x,
    y: centre.y,
    button,
    buttons: 0,
    clickCount,
    modifiers: modifiersMask,
  }, ctx.sessionId);
  cdp.push("Input.dispatchMouseEvent:mouseReleased");

  return { ok: true, action: clickCount > 1 ? "doubleClick" : "click", cursor, box, cdp };
}

/**
 * @param {ActionContext} ctx
 * @param {number} backendNodeId
 * @returns {Promise<ActionResult>}
 */
export function click(ctx, backendNodeId) {
  return pointerAction(ctx, backendNodeId, { clickCount: 1 });
}

/**
 * @param {ActionContext} ctx
 * @param {number} backendNodeId
 * @returns {Promise<ActionResult>}
 */
export function doubleClick(ctx, backendNodeId) {
  // clickCount 2, not two separate clicks: a browser distinguishes a
  // double-click from two fast clicks, and only the former opens a word
  // selection or a collapsed section.
  return pointerAction(ctx, backendNodeId, { clickCount: 2 });
}

/**
 * @param {ActionContext} ctx
 * @param {number} backendNodeId
 * @returns {Promise<ActionResult>}
 */
export function hover(ctx, backendNodeId) {
  return pointerAction(ctx, backendNodeId, { clickCount: 0 });
}

/**
 * Type into a field using real focus and real text insertion.
 *
 * `DOM.focus` rather than clicking: clicking to focus would also potentially
 * trigger the control's activation behaviour (a date picker opening, a dropdown
 * toggling) and, on a `<label>`-wrapped input, a navigation.
 *
 * `Input.insertText` rather than per-character `keyDown`/`char`/`keyUp`: it is
 * one CDP call instead of three per character, and it produces the same
 * `beforeinput`/`input` events. The per-character path exists for keys that are
 * *commands* rather than text — see `pressKey`.
 *
 * @param {ActionContext} ctx
 * @param {number} backendNodeId
 * @param {string} text
 * @param {{element?: {credential?: string, role?: string, axNode?: any, domAttrs?: any, dom?: any}}} [options]
 * @returns {Promise<ActionResult>}
 */
export async function typeInto(ctx, backendNodeId, text, options = {}) {
  // The gate uses the FULL C14 classifier, not a `type === "password"` check. A
  // one-time-code field is a credential too, and typing a 2FA code the model
  // invented is worse than typing a password it did not.
  //
  // The perception layer already classified this element at normalise time, with
  // the AX node AND the DOM attributes in hand. Re-classifying here from a
  // partial reconstruction would be strictly less accurate, so the stored
  // verdict wins when it exists and the classifier is the fallback.
  const element = options.element ?? {};
  const credential =
    element.credential ?? classifyCredential(element.axNode ?? element, element.domAttrs ?? element.dom);
  if (credential !== "none") {
    throw coded(
      "CREDENTIAL_FIELD_BLOCKED",
      `That field is a ${credential} field. The agent will not type into credential fields; ask the human to fill it in.`,
    );
  }
  const value = String(text ?? "").slice(0, MAX_TYPE_CHARS);
  if (!value) {
    throw coded("EMPTY_TEXT", "Refusing to focus a field with nothing to type.");
  }

  /** @type {any[]} */
  const cdp = [];
  await ctx.send("DOM.scrollIntoViewIfNeeded", { backendNodeId }, ctx.sessionId);
  cdp.push("DOM.scrollIntoViewIfNeeded");
  await ctx.send("DOM.focus", { backendNodeId }, ctx.sessionId);
  cdp.push("DOM.focus");
  await ctx.send("Input.insertText", { text: value }, ctx.sessionId);
  cdp.push("Input.insertText");

  const found = await locate(ctx, backendNodeId);
  return { ok: true, action: "type", cursor: { cursor: "cdp-fallback" }, box: found?.box, cdp };
}

/**
 * Dispatch a single key or an allowlisted chord.
 *
 * The modifier-down / key / modifier-up order is the contract C21 pins. Sending
 * the key first means the browser sees a bare keypress and the chord silently
 * does the wrong thing; sending modifier-up first means the chord never happens
 * at all.
 *
 * @param {ActionContext} ctx
 * @param {string} spec e.g. `"Enter"`, `"Ctrl+V"`, `"F5"`
 * @returns {Promise<ActionResult>}
 */
export async function pressKey(ctx, spec) {
  const decision = evaluateKey(spec);
  if (!decision.ok) throw coded(decision.code, decision.message);

  // The fence is checked BEFORE any dispatch. A refused chord must leave no
  // trace on the page — not a stray modifier stuck down.
  const { modifiers, key } = decision;
  /** @type {any[]} */
  const cdp = [];

  /**
   * The mask is CUMULATIVE: CDP reports which modifiers are held *at this
   * event*, so `Ctrl+V` is ctrl-down(2), v-down(2), v-up(2), ctrl-up(0). Sending
   * the full mask on every event, or zero on the key itself, is how a chord
   * becomes a bare letter.
   *
   * @param {string} type
   * @param {{key: string, mask: number}} options
   */
  const dispatch = async (type, { key: eventKey, mask }) => {
    await ctx.send(
      "Input.dispatchKeyEvent",
      {
        type,
        key: eventKey,
        code: eventKey,
        modifiers: mask,
        windowsVirtualKeyCode: virtualKeyCode(eventKey),
        nativeVirtualKeyCode: virtualKeyCode(eventKey),
      },
      ctx.sessionId,
    );
    cdp.push(`Input.dispatchKeyEvent:${type}:${eventKey}:${mask}`);
  };

  // Modifier name -> the `key` value Chromium expects.
  /** @type {Record<string, string>} */
  const MODIFIER_KEYS = { alt: "Alt", ctrl: "Control", meta: "Meta", shift: "Shift" };

  let held = 0;
  for (const modifier of modifiers) {
    const bit = modifierMask(modifier);
    await dispatch("rawKeyDown", { key: MODIFIER_KEYS[modifier] ?? modifier, mask: held | bit });
    held |= bit;
  }
  // `rawKeyDown` for the key itself: `keyDown` asks the browser to insert the
  // character, which for a chorded key would type a literal "v".
  await dispatch("rawKeyDown", { key, mask: held });
  await dispatch("keyUp", { key, mask: held });
  for (const modifier of [...modifiers].reverse()) {
    held &= ~modifierMask(modifier);
    await dispatch("keyUp", { key: MODIFIER_KEYS[modifier] ?? modifier, mask: held });
  }

  return { ok: true, action: "press", cursor: { cursor: "cdp-fallback" }, cdp };
}

/**
 * A small `windowsVirtualKeyCode` table.
 *
 * CDP accepts `key`/`code` alone for most input, but a virtual key code is what
 * lets the page distinguish arrow keys from printable characters, and what the
 * Windows `SendInput` path in Phase 8 needs. Only the allow-listed keys appear.
 *
 * @param {string} key
 * @returns {number}
 */
export function virtualKeyCode(key) {
  /** @type {Record<string, number>} */
  const codes = {
    enter: 13, tab: 9, escape: 27, space: 32,
    arrowup: 38, arrowdown: 40, arrowleft: 37, arrowright: 39,
    pageup: 33, pagedown: 34, home: 36, end: 35,
  };
  const lower = String(key ?? "").toLowerCase();
  if (lower in codes) return codes[lower];
  const fn = /^f([1-9]|1[0-2])$/.exec(lower);
  if (fn) return 111 + Number(fn[1]);
  if (lower.length === 1) return lower.toUpperCase().charCodeAt(0);
  return 0;
}

/**
 * @typedef {object} ScrollResult
 * @property {true} ok
 * @property {string} action
 * @property {{x: number, y: number, dx: number, dy: number}} scroll
 * @property {boolean} clamped whether the request exceeded MAX_SCROLL_DELTA
 */

/**
 * Scroll by a bounded delta.
 *
 * @param {ActionContext} ctx
 * @param {number} deltaX
 * @param {number} deltaY
 * @returns {Promise<ScrollResult>}
 */
export async function scrollBy(ctx, deltaX, deltaY) {
  const rawX = Number(deltaX ?? 0);
  const rawY = Number(deltaY ?? 0);
  if (!Number.isFinite(rawX) || !Number.isFinite(rawY)) {
    throw coded("INVALID_SCROLL", `Scroll delta must be a finite number, got (${deltaX}, ${deltaY}).`);
  }
  const clamp = (/** @type {number} */ n) =>
    Math.max(-MAX_SCROLL_DELTA, Math.min(MAX_SCROLL_DELTA, Math.trunc(n)));
  const x = clamp(rawX);
  const y = clamp(rawY);
  const clamped = x !== rawX || y !== rawY;

  await ctx.send("Input.dispatchMouseEvent", {
    type: "mouseWheel",
    x: 0,
    y: 0,
    deltaX: x,
    deltaY: y,
  }, ctx.sessionId);

  return { ok: true, action: "scroll", scroll: { x, y, dx: x, dy: y }, clamped };
}
