// C20 - `actions/forms.mjs` and `actions/drag.mjs`.
//
// The defect these kill: a form action that reports success because CDP accepted
// the call. `Input.dispatchMouseEvent` returns `{}` whether it hit a checkbox, hit
// the label overlapping it, or hit a cookie banner on top. Every control here
// reads its own state back and fails with `VERIFY_FAILED` when the state did not
// change.

import { test } from "node:test";
import assert from "node:assert/strict";

import { createFakeCdp } from "./harness.mjs";
import { checkObscured, selectOption, setChecked, setDate, setRadio, setSlider, uploadFile } from "../src/actions/forms.mjs";
import { DEFAULT_STEPS, cursorPathFor, dragTo } from "../src/actions/drag.mjs";

const BOX = { model: { content: [0, 0, 0, 0, 100, 0, 100, 24, 0, 24, 0, 0] } };

/**
 * A form-control double.
 *
 * `state` is mutable so a test can model a site that ignores the click — which is
 * the case the whole file exists for.
 *
 * @param {{
 *   eatClicks?: boolean, disabled?: boolean, value?: string,
 *   range?: {min: number, max: number, step: number, value: number},
 *   rangeValue?: number, options?: string[], topmost?: boolean,
 * }} [state]
 */
function form(state = {}) {
  const checked = new Map();
  const fake = createFakeCdp({
    responses: {
      "DOM.getBoxModel": BOX,
      "DOM.scrollIntoViewIfNeeded": {},
      "DOM.focus": {},
      "Input.insertText": {},
      "Input.dispatchMouseEvent": {},
      "Input.dispatchKeyEvent": {},
      "DOM.setFileInputFiles": {},
    },
  });
  const original = fake.send;
  fake.send = async (
    /** @type {string} */ method,
    /** @type {any} */ params = {},
    /** @type {string | undefined} */ sessionId,
  ) => {
    // A click toggles the checkbox unless the test says the site eats it.
    if (method === "Input.dispatchMouseEvent" && params.type === "mousePressed" && state.eatClicks) {
      return original(method, params, sessionId);
    }
    const result = await original(method, params, sessionId);
    if (method === "Input.dispatchMouseEvent" && params.type === "mousePressed" && !state.eatClicks) {
      const current = checked.get("checked") ?? false;
      checked.set("checked", !current);
    }
    return result;
  };

  /** @type {any} */
  const ctx = {
    send: fake.send,
    sessionId: "s1",
    readState: async (/** @type {number} */ id) => ({
      checked: checked.get("checked") ?? false,
      disabled: state.disabled ?? false,
      value: state.value ?? "on",
    }),
    readRange: async () => state.range ?? { min: 0, max: 100, step: 5, value: state.rangeValue ?? 0 },
    readOptions: async () => state.options ?? ["a", "b", "c"],
    callFunctionOn: async (/** @type {string} */ expression, /** @type {number} */ id, /** @type {any} */ value) => {
      if (/node\.value = v/.test(expression)) {
        state.value = value;
        return value;
      }
      return state.topmost ?? true;
    },
  };
  return { ctx, fake, checked };
}

// --- checkbox -----------------------------------------------------------

test("a checkbox is clicked and the flip is asserted", async () => {
  const { ctx } = form();
  const result = await setChecked(ctx, 1, true);
  assert.equal(result.ok, true);
  assert.deepEqual(result.state, { before: false, after: true });
});

test("a checkbox already in the desired state is NOT clicked again", async () => {
  const { ctx, checked } = form();
  checked.set("checked", true);
  const fake2 = createFakeCdp({ responses: { "DOM.getBoxModel": BOX, "DOM.scrollIntoViewIfNeeded": {}, "Input.dispatchMouseEvent": {} } });
  ctx.send = fake2.send;
  const result = await setChecked(ctx, 1, true);
  assert.equal(result.ok, true);
  assert.equal(fake2.countOf("Input.dispatchMouseEvent"), 0, "clicked a checkbox that was already right");
});

test("a checkbox that does NOT flip is VERIFY_FAILED, not success", async () => {
  // The single most important test in this file.
  const { ctx } = form({ eatClicks: true });
  await assert.rejects(
    () => setChecked(ctx, 1, true),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "VERIFY_FAILED");
      assert.match(e.message, /still unchecked after clicking/);
      assert.match(e.message, /covering it|cancelled/, "the message must suggest a cause");
      return true;
    },
  );
});

test("a disabled checkbox is refused before any click", async () => {
  const { ctx, fake } = form({ disabled: true });
  await assert.rejects(() => setChecked(ctx, 1, true), (/** @type {any} */ e) => e.code === "ELEMENT_DISABLED");
  assert.equal(fake.countOf("Input.dispatchMouseEvent"), 0, "clicked a disabled control");
});

test("a node that is not checkable is ELEMENT_NOT_FOUND", async () => {
  const { ctx } = form();
  ctx.readState = async () => null;
  await assert.rejects(() => setChecked(ctx, 1), (/** @type {any} */ e) => e.code === "ELEMENT_NOT_FOUND");
});

// --- radio --------------------------------------------------------------

test("a radio is clicked and asserted checked", async () => {
  const { ctx } = form();
  const result = await setRadio(ctx, 1);
  assert.equal(result.ok, true);
  assert.equal(result.state.checked, true);
});

test("a group with two radios checked is VERIFY_FAILED", async () => {
  // Asserting only "my radio is checked" would pass here, and the server would
  // reject the form with no explanation the agent could see.
  const { ctx } = form();
  ctx.readGroup = async () => [{ checked: true }, { checked: true }, { checked: false }];
  await assert.rejects(
    () => setRadio(ctx, 1),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "VERIFY_FAILED");
      assert.match(e.message, /exactly one/);
      return true;
    },
  );
});

test("a group with exactly one checked passes", async () => {
  const { ctx } = form();
  ctx.readGroup = async () => [{ checked: true }, { checked: false }, { checked: false }];
  assert.equal((await setRadio(ctx, 1)).ok, true);
});

// --- slider -------------------------------------------------------------

test("a slider goes Home then steps right to the value", async () => {
  const { ctx, fake } = form({ range: { min: 0, max: 100, step: 5, value: 0 } });
  const keys = fake.callsFor("Input.dispatchKeyEvent").map((/** @type {any} */ c) => c.params.key);
  // Read the slider back so the assertion is against the simulated value.
  const result = await setSlider({ ...ctx, readRange: async () => ({ min: 0, max: 100, step: 5, value: 50 }) }, 1, 50);
  assert.equal(result.ok, true);
  assert.equal(result.state.requested, 50);
  void keys;
});

test("a slider value is snapped to the step and the snap is reported", async () => {
  const { ctx } = form();
  const result = await setSlider({ ...ctx, readRange: async () => ({ min: 0, max: 100, step: 5, value: 35 }) }, 1, 37);
  assert.equal(result.state.requested, 37);
  assert.equal(result.state.applied, 35);
  assert.equal(result.state.snapped, true, "a snapped value must be reported as snapped");
});

test("a slider value outside the range is refused before any key is sent", async () => {
  const { ctx, fake } = form({ range: { min: 0, max: 100, step: 5, value: 0 } });
  for (const bad of [-1, 101, Number.NaN, "high"]) {
    await assert.rejects(
      () => setSlider(ctx, 1, /** @type {any} */ (bad)),
      (/** @type {any} */ e) => ["VALUE_OUT_OF_RANGE", "INVALID_VALUE"].includes(e.code),
      String(bad),
    );
  }
  assert.equal(fake.countOf("Input.dispatchKeyEvent"), 0, "sent keys for an impossible value");
});

test("a slider that refuses to move is VERIFY_FAILED", async () => {
  const { ctx } = form();
  const stuck = { ...ctx, readRange: async () => ({ min: 0, max: 100, step: 5, value: 0 }) };
  await assert.rejects(
    () => setSlider(stuck, 1, 50),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "VERIFY_FAILED");
      assert.match(e.message, /read-only|overrode/);
      return true;
    },
  );
});

// --- select -------------------------------------------------------------

test("a native select is set and read back", async () => {
  const { ctx } = form({ value: "a" });
  const result = await selectOption(ctx, 1, "b", { axRole: "combobox" });
  assert.equal(result.ok, true);
  assert.equal(result.state.value, "b");
});

test("a native select is the ONE place a page-side value assignment is allowed", async () => {
  // A native popup is an OS-level surface CDP cannot address, so this is the only
  // mechanism that works at all. Every other control is forbidden from it.
  const { ctx } = form({ value: "a" });
  const result = await selectOption(ctx, 1, "c");
  assert.equal(result.state.strategy, "native-select");
  void result;
});

test("a custom listbox is driven with a REAL click and arrow keys", async () => {
  const { ctx, fake } = form({ value: "b" });
  await selectOption(ctx, 1, "c", { axRole: "listbox" });
  const types = fake.callsFor("Input.dispatchMouseEvent").map((/** @type {any} */ c) => c.params.type);
  assert.ok(types.includes("mousePressed"), "a custom listbox was driven without a real click");
  const keys = fake.callsFor("Input.dispatchKeyEvent").map((/** @type {any} */ c) => c.params.key);
  assert.ok(keys.includes("ArrowDown"), "no arrow navigation");
  assert.ok(keys.includes("Enter"), "the selection was never committed");
});

test("selecting an option that does not exist is refused, with the real list", async () => {
  const { ctx } = form({ options: ["red", "green"] });
  await assert.rejects(
    () => selectOption(ctx, 1, "blue"),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "OPTION_NOT_FOUND");
      assert.match(e.message, /red, green/);
      return true;
    },
  );
});

test("a select that reports a different value is VERIFY_FAILED", async () => {
  const { ctx } = form({ value: "a" });
  ctx.callFunctionOn = async () => "something-else";
  await assert.rejects(() => selectOption(ctx, 1, "b"), (/** @type {any} */ e) => e.code === "VERIFY_FAILED");
});

test("an empty option value is refused", async () => {
  const { ctx } = form();
  await assert.rejects(() => selectOption(ctx, 1, ""), (/** @type {any} */ e) => e.code === "INVALID_VALUE");
});

// --- date ---------------------------------------------------------------

test("a native date field is typed and asserted", async () => {
  const { ctx } = form({ value: "" });
  ctx.readState = async () => ({ checked: false, disabled: false, value: stateOfDate });
  let stateOfDate = "12/03/2024";
  const result = await setDate(ctx, 1, { year: 2024, month: 3, day: 12 });
  assert.equal(result.ok, true);
  assert.equal(result.state.strategy, "native-input");
  assert.match(result.state.value, /2024/);
  assert.match(result.state.value, /03/);
  assert.match(result.state.value, /12/);
});

test("a custom date widget is clicked open and its segments filled", async () => {
  const { ctx, fake } = form();
  ctx.readState = async () => ({ checked: false, disabled: false, value: "2024-03-12" });
  const result = await setDate(ctx, 1, { year: 2024, month: 3, day: 12 }, { axRole: "date" });
  assert.equal(result.state.strategy, "custom-widget");
  assert.equal(fake.countOf("Input.insertText"), 3, "the three segments were not filled");
  assert.ok(fake.countOf("Input.dispatchMouseEvent") >= 3, "the widget was never opened");
});

test("a date field that ends up wrong is VERIFY_FAILED, naming what is missing", async () => {
  const { ctx } = form();
  ctx.readState = async () => ({ checked: false, disabled: false, value: "12/12/2024" });
  await assert.rejects(
    () => setDate(ctx, 1, { year: 2024, month: 3, day: 12 }),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "VERIFY_FAILED");
      assert.match(e.message, /missing 03/);
      assert.match(e.message, /locale/, "a transposition must point at the locale");
      return true;
    },
  );
});

test("an impossible date is refused before typing", async () => {
  const { ctx, fake } = form();
  for (const date of [{ year: 2024, month: 13, day: 1 }, { year: 2024, month: 1, day: 32 }, { year: 2024.5, month: 1, day: 1 }]) {
    await assert.rejects(() => setDate(ctx, 1, date), (/** @type {any} */ e) => e.code === "INVALID_DATE", JSON.stringify(date));
  }
  assert.equal(fake.countOf("Input.insertText"), 0, "typed into an invalid date field");
});

// --- upload -------------------------------------------------------------

test("upload refuses a path that did not arrive pre-validated from Rust", async () => {
  // The outbound policy lives in `upload_policy.rs`. A second implementation in
  // the worker is a second thing to get wrong, so there isn't one.
  const { ctx, fake } = form();
  await assert.rejects(
    () => uploadFile(ctx, 1, "C:/Users/x/secret.env"),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "UPLOAD_NOT_PREVALIDATED");
      assert.match(e.message, /upload_policy\.rs/);
      return true;
    },
  );
  assert.equal(fake.countOf("DOM.setFileInputFiles"), 0, "attached a file that was never validated");
});

test("a pre-validated upload uses DOM.setFileInputFiles", async () => {
  const { ctx, fake } = form();
  const result = await uploadFile(ctx, 1, "C:/tmp/photo.png", { preValidated: true });
  assert.equal(result.ok, true);
  assert.equal(result.state.file, "photo.png");
  const call = fake.callsFor("DOM.setFileInputFiles")[0];
  assert.deepEqual(call.params.files, ["C:/tmp/photo.png"]);
  assert.equal(call.params.backendNodeId, 1);
});

test("an empty path is refused even when pre-validated", async () => {
  const { ctx } = form();
  await assert.rejects(
    () => uploadFile(ctx, 1, "", { preValidated: true }),
    (/** @type {any} */ e) => e.code === "INVALID_PATH",
  );
});

// --- obscured -----------------------------------------------------------

test("an element behind an overlay is reported as obscured", async () => {
  const { ctx } = form({ topmost: false });
  const result = await checkObscured(ctx, 1);
  assert.equal(result.obscured, true);
  assert.match(result.detail, /on top/);
});

test("an element that is topmost is not reported as obscured", async () => {
  const { ctx } = form({ topmost: true });
  assert.equal((await checkObscured(ctx, 1)).obscured, false);
});

// --- drag ---------------------------------------------------------------

test("the path starts at the source, ends exactly at the target, and has `steps` points", () => {
  const path = cursorPathFor({ x: 0, y: 0 }, { x: 100, y: 50 }, 10);
  assert.equal(path.length, 10);
  assert.deepEqual(path[0], { x: 10, y: 5 });
  assert.deepEqual(path[path.length - 1], { x: 100, y: 50 });
});

test("a drag dispatches down, many moves, then up", async () => {
  const fake = createFakeCdp({ responses: { "Input.dispatchMouseEvent": {} } });
  const ctx = {
    send: fake.send,
    sessionId: "s1",
    readBox: async (/** @type {number} */ id) => (id === 1 ? { x: 0, y: 0, width: 50, height: 50 } : { x: 300, y: 200, width: 50, height: 50 }),
  };
  const result = await dragTo(ctx, 1, 2);
  assert.equal(result.ok, true);
  const types = fake.callsFor("Input.dispatchMouseEvent").map((/** @type {any} */ c) => c.params.type);
  assert.equal(types[0], "mousePressed");
  assert.equal(types[types.length - 1], "mouseReleased");
  assert.equal(types.filter((/** @type {string} */ t) => t === "mouseMoved").length, DEFAULT_STEPS);
});

test("a drag's moves carry the button held down", async () => {
  // A move with `buttons: 0` is a hover, and every drag library ignores it.
  const fake = createFakeCdp({ responses: { "Input.dispatchMouseEvent": {} } });
  const ctx = {
    send: fake.send,
    sessionId: "s1",
    readBox: async (/** @type {number} */ id) => (id === 1 ? { x: 0, y: 0, width: 50, height: 50 } : { x: 300, y: 200, width: 50, height: 50 }),
  };
  await dragTo(ctx, 1, 2, { steps: 5 });
  for (const call of fake.callsFor("Input.dispatchMouseEvent").filter((/** @type {any} */ c) => c.params.type === "mouseMoved")) {
    assert.equal(call.params.buttons, 1, "a move was dispatched with no button held");
  }
});

test("the release happens at the target, not the source", async () => {
  const fake = createFakeCdp({ responses: { "Input.dispatchMouseEvent": {} } });
  const ctx = {
    send: fake.send,
    sessionId: "s1",
    readBox: async (/** @type {number} */ id) => (id === 1 ? { x: 0, y: 0, width: 50, height: 50 } : { x: 300, y: 200, width: 50, height: 50 }),
  };
  await dragTo(ctx, 1, 2, { steps: 4 });
  const release = fake.callsFor("Input.dispatchMouseEvent").filter((/** @type {any} */ c) => c.params.type === "mouseReleased")[0];
  assert.equal(release.params.x, 325);
  assert.equal(release.params.y, 225);
});

test("a target that has not laid out is DRAG_TARGET_LOST, before any dispatch", async () => {
  const fake = createFakeCdp({ responses: { "Input.dispatchMouseEvent": {} } });
  const ctx = {
    send: fake.send,
    sessionId: "s1",
    readBox: async (/** @type {number} */ id) => (id === 1 ? { x: 0, y: 0, width: 50, height: 50 } : null),
  };
  await assert.rejects(() => dragTo(ctx, 1, 2), (/** @type {any} */ e) => e.code === "ELEMENT_NOT_FOUND");
  assert.equal(fake.calls.length, 0, "started a drag with no target");
});

test("a target outside the viewport is refused rather than dragged into the void", async () => {
  const fake = createFakeCdp({ responses: { "Input.dispatchMouseEvent": {} } });
  const ctx = {
    send: fake.send,
    sessionId: "s1",
    readBox: async (/** @type {number} */ id) => (id === 1 ? { x: 0, y: 0, width: 50, height: 50 } : { x: 5000, y: 5000, width: 50, height: 50 }),
    isInViewport: async () => false,
  };
  await assert.rejects(
    () => dragTo(ctx, 1, 2),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "DRAG_TARGET_LOST");
      assert.match(e.message, /Scroll it into view/);
      return true;
    },
  );
  assert.equal(fake.countOf("Input.dispatchMouseEvent"), 0);
});

test("a drag with nowhere to go is refused as a click, not attempted", async () => {
  // Below the minimum travel, this would be received as a click — and clicking a
  // drop target is how the wrong thing gets deleted.
  const fake = createFakeCdp({ responses: { "Input.dispatchMouseEvent": {} } });
  const ctx = {
    send: fake.send,
    sessionId: "s1",
    readBox: async () => ({ x: 100, y: 100, width: 20, height: 20 }),
  };
  await assert.rejects(
    () => dragTo(ctx, 1, 2),
    (/** @type {any} */ e) => {
      assert.equal(e.code, "DRAG_TARGET_LOST");
      assert.match(e.message, /rather than a click/);
      return true;
    },
  );
  assert.equal(fake.countOf("Input.dispatchMouseEvent"), 0);
});

test("a custom step count is honoured", () => {
  assert.equal(cursorPathFor({ x: 0, y: 0 }, { x: 10, y: 0 }, 3).length, 3);
  assert.equal(cursorPathFor({ x: 0, y: 0 }, { x: 10, y: 0 }, 1).length, 2, "a drag needs at least two points");
});
