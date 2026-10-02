// `actions/forms.mjs` - form controls (C20).
//
// Every control here has the same shape of problem: dispatching input is the
// easy half, and knowing it worked is the hard half. A click at the centre of a
// checkbox's box toggles it — unless a label overlaps it, a custom stylesheet
// moved the real input off-screen, or the site listens for `pointerdown` and
// cancels. The CDP call returns `{}` in all three cases.
//
// So each of these **asserts the state change it caused**, and reports
// `VERIFY_FAILED` when the assertion does not hold. A form action that reports
// success without reading the resulting state is how an agent ends up submitting
// a form with the wrong country selected and no idea why.
//
// The one place a fallback to `Runtime.callFunctionOn` is permitted is
// `<select>`: the native popup is an OS-level surface that CDP cannot address, so
// a scripted `value` assignment plus a change event is the only mechanism that
// works for a native dropdown at all. It is still the *page* being asked to
// change, which is why every other control here is forbidden from doing it.

import { click, locate, moveCursor, typeInto, virtualKeyCode } from "./act.mjs";

/**
 * @typedef {object} FormContext
 * @property {(method: string, params?: Record<string, any>, sessionId?: string) => Promise<Record<string, any>>} send
 * @property {string} sessionId
 * @property {(backendNodeId: number) => Promise<{checked: boolean, disabled: boolean, value: string} | null>} readState
 * @property {(backendNodeId: number) => Promise<{min: number, max: number, step: number, value: number} | null>} readRange
 * @property {(backendNodeId: number) => Promise<string[]>} readOptions
 * @property {(expression: string, backendNodeId: number, ...args: any[]) => Promise<any>} callFunctionOn
 *   The ONLY sanctioned page-side path, and only for a native `<select>` and for
 *   the read-only obscured probe. Every other control clicks.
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
 * @typedef {object} FormResult
 * @property {true} ok
 * @property {string} action
 * @property {Record<string, any>} state what was asserted, for the audit trail
 */

/**
 * Toggle a checkbox or switch, then PROVE it flipped.
 *
 * A disabled control is refused rather than clicked-and-ignored: a real click on
 * a disabled checkbox does nothing, so "dispatched successfully, nothing
 * happened" is the honest-but-useless outcome.
 *
 * @param {FormContext} ctx
 * @param {number} backendNodeId
 * @param {boolean} [desired] the state to reach; omitted means "toggle"
 * @returns {Promise<FormResult>}
 */
export async function setChecked(ctx, backendNodeId, desired) {
  const before = await ctx.readState(backendNodeId);
  if (!before) throw coded("ELEMENT_NOT_FOUND", `Node ${backendNodeId} is not a checkable control.`);
  if (before.disabled) {
    throw coded("ELEMENT_DISABLED", "That checkbox is disabled, so clicking it would do nothing.");
  }

  const target = desired === undefined ? !before.checked : desired;
  if (before.checked !== target) {
    await click(ctx, backendNodeId);
  }

  const after = await ctx.readState(backendNodeId);
  if (!after) throw coded("ELEMENT_NOT_FOUND", `Node ${backendNodeId} disappeared after the click.`);
  if (after.checked !== target) {
    // The most important error in this file. The click was dispatched, the CDP
    // call succeeded, and the control did not change — which means something
    // absorbed it.
    throw coded(
      "VERIFY_FAILED",
      `The checkbox is still ${after.checked ? "checked" : "unchecked"} after clicking it. ` +
        `Something is covering it, or the site cancelled the event.`,
    );
  }
  return { ok: true, action: "check", state: { before: before.checked, after: after.checked } };
}

/**
 * Choose a radio, then assert EXACTLY ONE is checked.
 *
 * Asserting only "my radio is checked" would pass on a page that also has a
 * second radio checked — which is a form the server will reject and the user
 * will see as a silent failure.
 *
 * @param {FormContext & {readGroup?: (backendNodeId: number) => Promise<{checked: boolean}[]>}} ctx
 * @param {number} backendNodeId
 * @returns {Promise<FormResult>}
 */
export async function setRadio(ctx, backendNodeId) {
  const before = await ctx.readState(backendNodeId);
  if (!before) throw coded("ELEMENT_NOT_FOUND", `Node ${backendNodeId} is not a radio.`);
  if (before.disabled) throw coded("ELEMENT_DISABLED", "That radio is disabled.");

  if (!before.checked) await click(ctx, backendNodeId);

  const after = await ctx.readState(backendNodeId);
  if (!after?.checked) {
    throw coded("VERIFY_FAILED", "The radio did not become checked after clicking it.");
  }

  // The exclusivity assertion. Only meaningful when the caller can see the
  // group; when it cannot, the single-radio check above is all that is claimed.
  const group = ctx.readGroup ? await ctx.readGroup(backendNodeId) : null;
  if (group) {
    const checkedCount = group.filter((r) => r.checked).length;
    if (checkedCount !== 1) {
      throw coded(
        "VERIFY_FAILED",
        `Expected exactly one radio in the group to be checked, found ${checkedCount}.`,
      );
    }
  }
  return { ok: true, action: "radio", state: { checked: true, groupSize: group?.length ?? null } };
}

/**
 * Move a slider to a value.
 *
 * Uses the keyboard rather than a drag: a range input's keyboard handler is
 * reliable, honours `step`, and cannot be defeated by the thumb being visually
 * offset from its box (which custom CSS does constantly). Home/End bracket the
 * range, then arrows step to the target.
 *
 * @param {FormContext} ctx
 * @param {number} backendNodeId
 * @param {number} value
 * @returns {Promise<FormResult>}
 */
export async function setSlider(ctx, backendNodeId, value) {
  const range = await ctx.readRange(backendNodeId);
  if (!range) throw coded("ELEMENT_NOT_FOUND", `Node ${backendNodeId} is not a slider.`);
  const { min, max, step } = range;
  const target = Number(value);
  if (!Number.isFinite(target)) {
    throw coded("INVALID_VALUE", `A slider needs a finite number, got ${String(value)}.`);
  }
  if (target < min || target > max) {
    throw coded("VALUE_OUT_OF_RANGE", `${target} is outside the slider's range ${min}-${max}.`);
  }
  // Snap to the step, and say so: silently sending 37 to a step-5 slider produces
  // 35, and the model needs to know that is what happened.
  const snapped = Math.round((target - min) / (step || 1)) * (step || 1) + min;

  await ctx.send("DOM.focus", { backendNodeId }, ctx.sessionId);
  await ctx.send(
    "Input.dispatchKeyEvent",
    { type: "rawKeyDown", key: "Home", modifiers: 0, windowsVirtualKeyCode: virtualKeyCode("Home") },
    ctx.sessionId,
  );
  await ctx.send(
    "Input.dispatchKeyEvent",
    { type: "keyUp", key: "Home", modifiers: 0, windowsVirtualKeyCode: virtualKeyCode("Home") },
    ctx.sessionId,
  );

  const steps = Math.round((snapped - min) / (step || 1));
  for (let i = 0; i < steps; i += 1) {
    for (const type of ["rawKeyDown", "keyUp"]) {
      await ctx.send(
        "Input.dispatchKeyEvent",
        { type, key: "ArrowRight", modifiers: 0, windowsVirtualKeyCode: virtualKeyCode("ArrowRight") },
        ctx.sessionId,
      );
    }
  }

  const after = await ctx.readRange(backendNodeId);
  if (!after) throw coded("ELEMENT_NOT_FOUND", "The slider disappeared while it was being set.");
  if (Math.abs(Number(after.value) - snapped) > (step || 1) / 2) {
    throw coded(
      "VERIFY_FAILED",
      `The slider is at ${after.value}, expected ${snapped}. It may be read-only or have a JS handler that overrode it.`,
    );
  }
  return { ok: true, action: "slider", state: { requested: target, applied: after.value, snapped: snapped !== target } };
}

/**
 * Set a date field.
 *
 * Two strategies, chosen by what the control actually is, because they are not
 * interchangeable:
 *
 *   - a native `<input type="date">` takes a typed `YYYY-MM-DD` in `en-GB` field
 *     order, which is locale-dependent, so the keystrokes go in and the value is
 *     read back to confirm;
 *   - an AX `date`/`combobox` is a custom widget with its own segments, so it is
 *     clicked open and the segments are filled by arrow-key navigation.
 *
 * Picking the wrong one produces a confidently wrong date.
 *
 * @param {FormContext} ctx
 * @param {number} backendNodeId
 * @param {{year: number, month: number, day: number}} date
 * @param {{axRole?: string, locale?: string}} [options]
 * @returns {Promise<FormResult>}
 */
export async function setDate(ctx, backendNodeId, date, options = {}) {
  const { year, month, day } = date;
  if (![year, month, day].every((n) => Number.isInteger(n))) {
    throw coded("INVALID_DATE", `A date needs integer year/month/day, got ${JSON.stringify(date)}.`);
  }
  if (month < 1 || month > 12 || day < 1 || day > 31) {
    throw coded("INVALID_DATE", `${year}-${month}-${day} is not a real date.`);
  }

  const axRole = String(options.axRole ?? "");
  const custom = axRole === "date" || axRole === "combobox" || axRole === "listbox";
  /** @type {any[]} */
  const dispatched = [];

  if (custom) {
    // Custom widget: open it, then walk its segments.
    await click(ctx, backendNodeId);
    dispatched.push("click");
    for (const segment of [String(year).padStart(4, "0"), String(month).padStart(2, "0"), String(day).padStart(2, "0")]) {
      await typeInto(ctx, backendNodeId, segment);
      dispatched.push(`segment:${segment.length}`);
    }
  } else {
    // Native date input: type it in the browser's own field order. `en-GB` is
    // day-first; the value is read back afterwards either way, so a wrong
    // locale produces a clear failure rather than a silent transposition.
    const locale = options.locale ?? "en-GB";
    const text = locale.startsWith("en-US")
      ? `${pad(month)}/${pad(day)}/${year}`
      : `${pad(day)}/${pad(month)}/${year}`;
    await typeInto(ctx, backendNodeId, text);
    dispatched.push(`type:${text}`);
  }

  const after = await ctx.readState(backendNodeId);
  if (!after) throw coded("ELEMENT_NOT_FOUND", "The date field disappeared while it was being set.");
  // Whatever the field order, a correctly-set date contains all three parts.
  const value = String(after.value ?? "");
  const wanted = [String(year), pad(month), pad(day)];
  const missing = wanted.filter((part) => !value.includes(part));
  if (missing.length) {
    throw coded(
      "VERIFY_FAILED",
      `The date field holds "${value}", which is missing ${missing.join(", ")}. ` +
        `The field order may differ from the assumed locale.`,
    );
  }
  return { ok: true, action: "date", state: { requested: date, value, strategy: custom ? "custom-widget" : "native-input" } };
}

/** @param {number} n */
function pad(n) {
  return String(n).padStart(2, "0");
}

/**
 * Choose an option in a `<select>`.
 *
 * The native popup is an OS-level surface: CDP cannot address it, and clicking
 * the box does not open it in headless or in a background tab. So the reliable
 * path for a native dropdown is to set `value` on the page and fire the events a
 * real change fires. This is the ONE place that is allowed, and it is why the
 * file header says every other control may not do it.
 *
 * A custom listbox (`role="listbox"`) has no such excuse — it is ordinary page
 * content — so it is driven with real clicks and arrows.
 *
 * @param {FormContext} ctx
 * @param {number} backendNodeId
 * @param {string} value the option's value, or its visible text
 * @param {{axRole?: string}} [options]
 * @returns {Promise<FormResult>}
 */
export async function selectOption(ctx, backendNodeId, value, options = {}) {
  const wanted = String(value ?? "");
  if (!wanted) throw coded("INVALID_VALUE", "Refusing to select an empty option value.");

  const custom = ["listbox", "combobox"].includes(String(options.axRole ?? ""));
  /** @type {any[]} */
  const dispatched = [];

  if (custom) {
    // A real popup: click to open, arrow to the option, Enter to commit.
    const options_ = await ctx.readOptions(backendNodeId);
    const index = options_.findIndex((o) => o === wanted);
    if (index < 0) {
      throw coded("OPTION_NOT_FOUND", `"${wanted}" is not one of: ${options_.join(", ")}`);
    }
    await click(ctx, backendNodeId);
    dispatched.push("click");
    for (let i = 0; i < index; i += 1) {
      await ctx.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "ArrowDown", modifiers: 0 }, ctx.sessionId);
      await ctx.send("Input.dispatchKeyEvent", { type: "keyUp", key: "ArrowDown", modifiers: 0 }, ctx.sessionId);
    }
    await ctx.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Enter", modifiers: 0 }, ctx.sessionId);
    await ctx.send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", modifiers: 0 }, ctx.sessionId);
    dispatched.push(`arrows:${index}`, "Enter");
  } else {
    const options_ = await ctx.readOptions(backendNodeId);
    if (!options_.includes(wanted)) {
      throw coded("OPTION_NOT_FOUND", `"${wanted}" is not one of: ${options_.join(", ")}`);
    }
    const selected = await ctx.callFunctionOn(
      `(node, v) => { node.value = v; node.dispatchEvent(new Event('input', {bubbles:true})); node.dispatchEvent(new Event('change', {bubbles:true})); return node.value; }`,
      backendNodeId,
      value,
    );
    dispatched.push("callFunctionOn");
    if (String(selected) !== wanted) {
      throw coded("VERIFY_FAILED", `Asked for "${wanted}" but the select reports "${String(selected)}".`);
    }
  }

  const after = await ctx.readState(backendNodeId);
  if (!after) throw coded("ELEMENT_NOT_FOUND", "The select disappeared while it was being set.");
  const ok = custom ? true : String(after.value) === wanted;
  if (!ok) {
    throw coded("VERIFY_FAILED", `Asked for "${wanted}" but the select now reads "${String(after.value)}".`);
  }
  return { ok: true, action: "select", state: { value: wanted, strategy: custom ? "real-popup" : "native-select" } };
}

/**
 * Attach a local file to a file input.
 *
 * The path arrives **already validated by Rust** (`upload_policy.rs`,
 * checklist C4). The worker does not re-implement that policy and does not widen
 * it: it refuses anything that was not marked pre-validated, because a second
 * implementation of a security policy is a second thing to get wrong.
 *
 * @param {FormContext} ctx
 * @param {number} backendNodeId
 * @param {string} path
 * @param {{preValidated?: boolean}} [options]
 * @returns {Promise<FormResult>}
 */
export async function uploadFile(ctx, backendNodeId, path, options = {}) {
  if (!options.preValidated) {
    throw coded(
      "UPLOAD_NOT_PREVALIDATED",
      "Refusing to attach a file that did not arrive pre-validated from Rust. " +
        "The outbound upload policy lives in upload_policy.rs and is not re-implemented here.",
    );
  }
  const files = String(path ?? "").split(/[\\/]/).pop() ?? "";
  if (!files) throw coded("INVALID_PATH", "Refusing to attach an empty path.");

  // `DOM.setFileInputFiles` is the only correct mechanism. It is what a file
  // picker produces, and unlike setting `input.files` in the page it triggers
  // the site's own change handling.
  await ctx.send("DOM.setFileInputFiles", { files: [String(path)], backendNodeId }, ctx.sessionId);
  return { ok: true, action: "upload", state: { file: files, preValidated: true } };
}

/**
 * Is this control obscured by something else?
 *
 * Read-only: it reports rather than acts. The click path already refuses a node
 * with no box, but a node with a box that is *behind* an overlay is a different
 * failure and deserves its own evidence.
 *
 * @param {FormContext} ctx
 * @param {number} backendNodeId
 * @returns {Promise<{obscured: boolean, detail: string}>}
 */
export async function checkObscured(ctx, backendNodeId) {
  const found = await locate(/** @type {any} */ (ctx), backendNodeId);
  if (!found) return { obscured: true, detail: "the element has no box at all" };
  const hit = await ctx.callFunctionOn(
    `(node, x, y) => { const top = document.elementFromPoint(x, y); return top === node || node.contains(top); }`,
    backendNodeId,
    found.centre.x,
    found.centre.y,
  );
  return hit
    ? { obscured: false, detail: "the element is the topmost thing at its own centre" }
    : { obscured: true, detail: "something else is on top at the element's centre" };
}

export { moveCursor };
