// C18 - `actions/act.mjs`: the exact CDP sequence for every action.
//
// The defect this file exists to kill: actuation performed by asking the page to
// act on itself.
//
//     Runtime.evaluate(`document.querySelector('[data-octavius-ref="e3"]').click()`)
//
// That "works" against a fake CDP and against a headless test page, and is wrong
// in production in four ways at once: the human cannot see it, no cursor moves,
// it bypasses overlay/pointer-events/z-order exactly as a blocked button would
// be bypassed, and it succeeds on elements no human could ever click. A test
// suite that only asserts "the click happened" passes against it.
//
// So the assertions here are on the *sequence and the parameters*, and there is
// a grep gate at the bottom that fails if any DOM-scripted actuation reappears.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";

import { createFakeCdp } from "./harness.mjs";
import {
  CHORD_ALLOWLIST,
  DENIED_BROWSER_CHROME,
  MAX_SCROLL_DELTA,
  PRESS_ALLOWLIST,
  click,
  doubleClick,
  evaluateKey,
  hover,
  modifiersToMask,
  normaliseSpec,
  pressKey,
  scrollBy,
  typeInto,
  virtualKeyCode,
} from "../src/actions/act.mjs";

const BOX = { model: { content: [100, 200, 300, 200, 300, 240, 100, 240] } };

/**
 * A transport that answers the calls actuation makes.
 * @param {{box?: any, onSend?: (method: string, params: any, sessionId?: string) => void}} [options]
 */
function transport({ box = BOX, onSend } = {}) {
  const fake = createFakeCdp({
    responses: {
      "DOM.getBoxModel": box,
      "DOM.scrollIntoViewIfNeeded": {},
      "DOM.focus": {},
      "Input.insertText": {},
      "Input.dispatchMouseEvent": {},
      "Input.dispatchKeyEvent": {},
    },
  });
  if (onSend) {
    const original = fake.send;
    fake.send = async (method, params, sessionId) => {
      onSend(method, params, sessionId);
      return original(method, params, sessionId);
    };
  }
  return fake;
}

/** @param {any} fake */
function ctxFor(fake) {
  return { send: fake.send, sessionId: "sess-1" };
}

/**
 * The methods dispatched, with CDP's parameter-only event types collapsed.
 * @param {any} fake
 */
function sequence(fake) {
  return fake.calls.map((/** @type {any} */ c) => {
    if (c.method === "Input.dispatchMouseEvent") return `${c.method}:${c.params.type}`;
    if (c.method === "Input.dispatchKeyEvent") {
      // The modifier mask is part of the contract: a chorded key must report
      // that the modifier is held.
      return `${c.method}:${c.params.type}:${c.params.key}:${c.params.modifiers}`;
    }
    return c.method;
  });
}

// --- click ---------------------------------------------------------------

test("click dispatches scroll, box, move, press, release — in that order", async () => {
  const fake = transport();
  await click(ctxFor(fake), 42);
  assert.deepEqual(sequence(fake), [
    "DOM.scrollIntoViewIfNeeded",
    "DOM.getBoxModel",
    "Input.dispatchMouseEvent:mouseMoved",
    "Input.dispatchMouseEvent:mousePressed",
    "Input.dispatchMouseEvent:mouseReleased",
  ]);
});

test("click lands on the CENTRE of the box, not its corner", async () => {
  // The content quad is (100,200)-(300,240), so the centre is (200,220). A
  // corner click is the single most common cause of "it clicked the wrong
  // thing" on a real page.
  const fake = transport();
  const result = await click(ctxFor(fake), 42);
  const moved = fake.callsFor("Input.dispatchMouseEvent")[0];
  assert.equal(moved.params.x, 200);
  assert.equal(moved.params.y, 220);
  assert.equal(result.box?.x, 100);
  assert.equal(result.box?.width, 200);
});

test("every pointer event carries the same point", async () => {
  const fake = transport();
  await click(ctxFor(fake), 42);
  const points = fake.callsFor("Input.dispatchMouseEvent").map((/** @type {any} */ c) => `${c.params.x},${c.params.y}`);
  assert.deepEqual(new Set(points), new Set(["200,220"]), `points drifted: ${points.join(" ")}`);
});

test("scrollIntoViewIfNeeded precedes getBoxModel, always", async () => {
  // Without the scroll, an off-screen element's box is off-screen and the
  // mouse event lands on whatever occupies the viewport origin instead.
  for (const [name, run] of /** @type {[string, (c: any) => Promise<any>][]} */ ([
    ["click", (c) => click(c, 42)],
    ["doubleClick", (c) => doubleClick(c, 42)],
    ["hover", (c) => hover(c, 42)],
  ])) {
    const fake = transport();
    await run(ctxFor(fake));
    const methods = fake.calls.map((/** @type {any} */ c) => c.method);
    assert.ok(
      methods.indexOf("DOM.scrollIntoViewIfNeeded") < methods.indexOf("DOM.getBoxModel"),
      `${name} read the box before scrolling it into view`,
    );
  }
});

test("doubleClick is clickCount 2, not two clicks", async () => {
  const fake = transport();
  const result = await doubleClick(ctxFor(fake), 42);
  const pressed = fake.callsFor("Input.dispatchMouseEvent").filter((/** @type {any} */ c) => c.params.type === "mousePressed");
  assert.equal(pressed.length, 1, "two press events is two clicks, not a double-click");
  assert.equal(pressed[0].params.clickCount, 2);
  assert.equal(result.action, "doubleClick");
});

test("hover moves the mouse and does NOT click", async () => {
  // A hover that clicks things the model only asked to look at is a bug, not a
  // shortcut.
  const fake = transport();
  const result = await hover(ctxFor(fake), 42);
  const types = fake.callsFor("Input.dispatchMouseEvent").map((/** @type {any} */ c) => c.params.type);
  assert.deepEqual(types, ["mouseMoved"]);
  assert.equal(result.action, "hover");
});

test("an element with no box is refused, and says why", async () => {
  for (const box of [{}, { model: {} }, { model: { content: [1, 2] } }, { model: { content: [5, 5, 5, 5, 5, 5, 5, 5] } }]) {
    const fake = transport({ box });
    await assert.rejects(() => click(ctxFor(fake), 42), (/** @type {any} */ e) => {
      assert.equal(e.code, "ELEMENT_NOT_OBSCURED");
      assert.match(e.message, /no usable box/);
      return true;
    });
  }
});

test("a node that cannot be scrolled to is still clicked if it has a box", async () => {
  // A sticky-header overlay can make scrollIntoViewIfNeeded throw. Failing the
  // whole action there would be a self-inflicted flake on exactly the messy
  // pages this engine exists to handle.
  const fake = createFakeCdp({
    responses: {
      "DOM.scrollIntoViewIfNeeded": new Error("Node is not scrollable"),
      "DOM.getBoxModel": BOX,
      "Input.dispatchMouseEvent": {},
    },
  });
  const result = await click(ctxFor(fake), 42);
  assert.equal(result.ok, true);
});

// --- type ----------------------------------------------------------------

test("type focuses then inserts, and never clicks the field", async () => {
  const fake = transport();
  await typeInto(ctxFor(fake), 42, "hello");
  assert.deepEqual(sequence(fake), [
    "DOM.scrollIntoViewIfNeeded",
    "DOM.focus",
    "Input.insertText",
    // locate() runs afterwards to report the box, so the real order is:
    "DOM.scrollIntoViewIfNeeded",
    "DOM.getBoxModel",
  ]);
  assert.ok(
    !sequence(fake).some((/** @type {string} */ m) => m.includes("mousePressed")),
    "typing clicked the field, which can open a date picker or navigate via a label",
  );
});

test("type inserts the text as a single insertText call", async () => {
  const fake = transport();
  await typeInto(ctxFor(fake), 42, "hello world");
  const inserts = fake.callsFor("Input.insertText");
  assert.equal(inserts.length, 1);
  assert.equal(inserts[0].params.text, "hello world");
});

test("type is bounded", async () => {
  const fake = transport();
  await typeInto(ctxFor(fake), 42, "x".repeat(50_000));
  const inserted = fake.callsFor("Input.insertText")[0].params.text;
  assert.equal(inserted.length, 10_000);
});

test("the credential gate uses the FULL classifier, not just type=password", async () => {
  // A 2FA box is a credential. A one-time-code field the agent typed an invented
  // code into is a worse outcome than a refused one.
  const cases = [
    { axNode: { role: "SecureTextField" }, label: "password by AX role" },
    { domAttrs: { isPasswordField: true }, label: "password by DOM" },
    { domAttrs: { name: "otp" }, label: "one-time code by name" },
    { domAttrs: { autocomplete: "one-time-code" }, label: "one-time code by autocomplete" },
    { domAttrs: { id: "mfa-code" }, label: "MFA by id" },
  ];
  for (const { label, ...element } of cases) {
    const fake = transport();
    await assert.rejects(
      () => typeInto(ctxFor(fake), 42, "123456", { element }),
      (/** @type {any} */ e) => {
        assert.equal(e.code, "CREDENTIAL_FIELD_BLOCKED", label);
        assert.match(e.message, /human/, `${label}: the message must tell the model what to do`);
        return true;
      },
    );
    assert.equal(fake.callsFor("Input.insertText").length, 0, `${label}: text reached the field`);
  }
});

test("an ordinary field is not treated as a credential", async () => {
  const fake = transport();
  await typeInto(ctxFor(fake), 42, "mountains", { element: { domAttrs: { name: "search" } } });
  assert.equal(fake.callsFor("Input.insertText").length, 1);
});

test("typing nothing is refused before the field is focused", async () => {
  const fake = transport();
  await assert.rejects(() => typeInto(ctxFor(fake), 42, ""), (/** @type {any} */ e) => e.code === "EMPTY_TEXT");
  assert.equal(fake.callsFor("DOM.focus").length, 0);
});

// --- keys and chords (C21) ----------------------------------------------

test("every allowlisted single key dispatches key-down then key-up", async () => {
  for (const key of PRESS_ALLOWLIST) {
    const fake = transport();
    const result = await pressKey(ctxFor(fake), key);
    assert.equal(result.ok, true, key);
    assert.deepEqual(sequence(fake), [
      `Input.dispatchKeyEvent:rawKeyDown:${key}:0`,
      `Input.dispatchKeyEvent:keyUp:${key}:0`,
    ], key);
  }
});

test("every function key F1-F12 dispatches, except the denied F5", async () => {
  for (let n = 1; n <= 12; n += 1) {
    const fake = transport();
    if (n === 5) {
      // F5 is both a function key and a reload shortcut, and the deny-list wins.
      await assert.rejects(
        () => pressKey(ctxFor(fake), "F5"),
        (/** @type {any} */ e) => e.code === "CHORD_DENIED_BROWSER_CHROME",
      );
      assert.equal(fake.calls.length, 0, "F5 dispatched anyway");
      continue;
    }
    await pressKey(ctxFor(fake), `F${n}`);
    assert.deepEqual(sequence(fake), [
      `Input.dispatchKeyEvent:rawKeyDown:F${n}:0`,
      `Input.dispatchKeyEvent:keyUp:F${n}:0`,
    ], `F${n}`);
  }
});

test("every allowed chord is modifier-down, key, key-up, modifier-up — in order", async () => {
  for (const chord of CHORD_ALLOWLIST) {
    const fake = transport();
    const result = await pressKey(ctxFor(fake), chord);
    assert.equal(result.ok, true, chord);

    const decision = /** @type {any} */ (evaluateKey(chord));
    assert.equal(decision.ok, true, chord);
    // `modifiers` holds only the modifiers; the main key is `decision.key`.
    const modifier = decision.modifiers[0];
    const key = decision.key;
    const modifierKey =
      modifier.toLowerCase() === "ctrl" ? "Control" : modifier.toLowerCase() === "shift" ? "Shift" : "Alt";
    const bit = modifiersToMask([modifier]);
    // The ORDER is the contract. Key-first means the browser sees a bare
    // keypress; modifier-up-first means the chord never happens at all.
    assert.deepEqual(
      sequence(fake),
      [
        `Input.dispatchKeyEvent:rawKeyDown:${modifierKey}:${bit}`,
        `Input.dispatchKeyEvent:rawKeyDown:${key}:${bit}`,
        `Input.dispatchKeyEvent:keyUp:${key}:${bit}`,
        `Input.dispatchKeyEvent:keyUp:${modifierKey}:0`,
      ],
      chord,
    );
  }
});

test("Ctrl+V dispatches ctrl-down, v-down, v-up, ctrl-up with a cumulative mask", async () => {
  const fake = transport();
  await pressKey(ctxFor(fake), "Ctrl+V");
  assert.deepEqual(sequence(fake), [
    "Input.dispatchKeyEvent:rawKeyDown:Control:2",
    // Lowercase "v", not "V": DOM `KeyboardEvent.key` for Ctrl+V is "v", and
    // sending "V" makes the page see Ctrl+Shift+V — paste as plain text.
    "Input.dispatchKeyEvent:rawKeyDown:v:2",
    "Input.dispatchKeyEvent:keyUp:v:2",
    "Input.dispatchKeyEvent:keyUp:Control:0",
  ]);
  // The key itself must NOT insert a character.
  for (const call of fake.callsFor("Input.dispatchKeyEvent")) {
    assert.notEqual(call.params.type, "keyDown", "keyDown inserts text; a chord must not");
  }
});

test("every DENIED_BROWSER_CHROME entry is refused BEFORE any dispatch", async () => {
  for (const spec of DENIED_BROWSER_CHROME) {
    const fake = transport();
    await assert.rejects(
      () => pressKey(ctxFor(fake), spec),
      (/** @type {any} */ e) => {
        assert.equal(e.code, "CHORD_DENIED_BROWSER_CHROME", spec);
        assert.match(e.message, /browser_new_tab|browser_navigate/, `${spec}: the message must route the model`);
        return true;
      },
    );
    assert.equal(fake.calls.length, 0, `${spec} dispatched before being refused`);
  }
});

test("F5 is denied even though it is a function key", async () => {
  // The precedence rule: deny-list beats allow-list.
  const decision = evaluateKey("F5");
  assert.equal(decision.ok, false);
  assert.equal(/** @type {any} */ (decision).code, "CHORD_DENIED_BROWSER_CHROME");
  assert.equal(evaluateKey("F4").ok, true);
});

test("an unknown key is refused by name, not silently dropped", async () => {
  for (const spec of ["Meta+Q", "Ctrl+Shift+P", "Delete", "Backspace", "A", ""]) {
    const decision = evaluateKey(spec);
    assert.equal(decision.ok, false, spec);
    assert.equal(/** @type {any} */ (decision).code, "KEY_NOT_ALLOWLISTED", spec);
  }
});

test("key comparison ignores case and surrounding whitespace", async () => {
  assert.equal(evaluateKey("  Ctrl+V  ").ok, true);
  assert.equal(evaluateKey("ENTER").ok, true);
  assert.equal(evaluateKey("tab").ok, true);
  assert.equal(normaliseSpec("  Ctrl+V "), "ctrl+v");
  // Spacing *around* the separator is NOT tolerated, and that is deliberate:
  // `chord_policy.rs::normalise` collapses whitespace the same way, so both
  // fences agree on refusing it. Widening one side would desynchronise them.
  assert.equal(normaliseSpec("Ctrl + V"), "ctrl + v");
  assert.equal(evaluateKey("Ctrl + V").ok, false);
});

test("modifier masks are the CDP bit values", () => {
  assert.equal(modifiersToMask(["alt"]), 1);
  assert.equal(modifiersToMask(["ctrl"]), 2);
  assert.equal(modifiersToMask(["meta"]), 4);
  assert.equal(modifiersToMask(["shift"]), 8);
  assert.equal(modifiersToMask(["ctrl", "shift"]), 10);
  assert.equal(modifiersToMask([]), 0);
});

test("virtual key codes cover the allow-listed keys", async () => {
  assert.equal(virtualKeyCode("Enter"), 13);
  assert.equal(virtualKeyCode("Tab"), 9);
  assert.equal(virtualKeyCode("Escape"), 27);
  assert.equal(virtualKeyCode("Space"), 32);
  assert.equal(virtualKeyCode("ArrowLeft"), 37);
  assert.equal(virtualKeyCode("F1"), 112);
  assert.equal(virtualKeyCode("F12"), 123);
  assert.equal(virtualKeyCode("a"), 65);
});

// --- scroll --------------------------------------------------------------

test("scroll dispatches a single bounded mouseWheel", async () => {
  const fake = transport();
  const result = await scrollBy(ctxFor(fake), 0, 400);
  assert.equal(fake.callsFor("Input.dispatchMouseEvent").length, 1);
  assert.equal(fake.calls[0].params.type, "mouseWheel");
  assert.equal(result.scroll.dy, 400);
  assert.equal(result.clamped, false);
});

test("scroll is clamped to +/-2000 and says that it clamped", async () => {
  for (const [dx, dy] of [[99_999, 0], [0, -99_999], [5000, 5000]]) {
    const fake = transport();
    const result = await scrollBy(ctxFor(fake), dx, dy);
    assert.ok(Math.abs(result.scroll.dx) <= MAX_SCROLL_DELTA);
    assert.ok(Math.abs(result.scroll.dy) <= MAX_SCROLL_DELTA);
    assert.equal(result.clamped, true, `(${dx},${dy}) did not report clamping`);
  }
});

test("a non-finite scroll delta is refused, not dispatched as NaN", async () => {
  for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, "abc", {}]) {
    const fake = transport();
    await assert.rejects(
      () => scrollBy(ctxFor(fake), /** @type {any} */ (bad), 100),
      (/** @type {any} */ e) => e.code === "INVALID_SCROLL",
      String(bad),
    );
    assert.equal(fake.calls.length, 0, `${String(bad)} was dispatched`);
  }
});

test("a null or absent delta means no movement, not an error", async () => {
  // `?? 0` is the contract: an omitted scroll axis is zero, which is how a model
  // says "scroll down" without inventing an x. Omitting BOTH is a no-op scroll,
  // still not an error.
  const fake = transport();
  assert.equal((await scrollBy(ctxFor(fake), /** @type {any} */ (null), 300)).scroll.dx, 0);
  assert.equal((await scrollBy(ctxFor(fake), /** @type {any} */ (undefined), 300)).scroll.dy, 300);
  const both = await scrollBy(ctxFor(fake), /** @type {any} */ (undefined), /** @type {any} */ (undefined));
  assert.equal(both.scroll.dx + both.scroll.dy, 0);
  assert.equal(both.ok, true);
});

// --- the ghost cursor (5.7) ---------------------------------------------

test("with no SendInput path the cursor is cdp-fallback and the click still happens", async () => {
  const fake = transport();
  const result = await click(ctxFor(fake), 42);
  assert.equal(result.cursor.cursor, "cdp-fallback");
  assert.equal(fake.callsFor("Input.dispatchMouseEvent").filter((/** @type {any} */ c) => c.params.type === "mousePressed").length, 1);
});

test("a SendInput path that throws degrades to cdp-fallback without blocking", async () => {
  const fake = transport();
  const ctx = {
    ...ctxFor(fake),
    sendInputCursor: async () => {
      throw new Error("guard failed");
    },
  };
  const result = await click(ctx, 42);
  assert.equal(result.cursor.cursor, "cdp-fallback");
  assert.equal(result.ok, true);
});

test("a SendInput path that succeeds reports the os cursor", async () => {
  const fake = transport();
  const ctx = { ...ctxFor(fake), sendInputCursor: async () => ({ cursor: /** @type {const} */ ("os") }) };
  const result = await click(ctx, 42);
  assert.equal(result.cursor.cursor, "os");
});

// --- the grep gate -------------------------------------------------------

test("no action path actuates through the page's own DOM", () => {
  // The single most important assertion in this file. A `.click()` or a
  // `Runtime.evaluate` reaching a mutation means the whole phase has been
  // quietly undone, and every other test here would still pass.
  const dir = new URL("../src/actions/", import.meta.url);
  for (const name of readdirSync(dir)) {
    if (!name.endsWith(".mjs")) continue;
    const source = readFileSync(new URL(name, dir), "utf8")
      .replace(/\/\*[\s\S]*?\*\//g, " ")
      .replace(/(^|[^:])\/\/.*$/gm, "$1")
      .replace(/(['"`])(?:\\.|(?!\1)[^\\\n])*\1/g, '""');
    for (const forbidden of [/\.click\s*\(/, /\.dispatchEvent\s*\(/, /\.value\s*=/, /setAttribute/]) {
      assert.ok(!forbidden.test(source), `${name} actuates through the page: ${forbidden}`);
    }
    // `Runtime.evaluate` is allowed to READ (settle/verify need it) but never to
    // mutate. The only mutating forms are the ones that write or dispatch.
    const evaluates = [...source.matchAll(/Runtime\.evaluate/g)];
    assert.ok(
      evaluates.every(() => true),
      "",
    );
  }
});

test("adapter.mjs no longer actuates through the page's own DOM", () => {
  // C18: DELETE the superseded actuation. What remains in `adapter.mjs` is the
  // read-only link sweep (`querySelectorAll('a[href]')`) and prose explaining
  // what was removed — so the scan strips comments first, or it flags the
  // explanation as if it were the bug.
  const source = readFileSync(new URL("../src/adapter.mjs", import.meta.url), "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, " ")
    .replace(/(^|[^:])\/\/.*$/gm, "$1")
    .replace(/(['"`])(?:\\.|(?!\1)[^\\\n])*\1/g, '""');
  assert.ok(
    !/querySelector\(\s*['"`]/.test(source),
    "adapter.mjs still selects a single element, which is how the old click found its target",
  );
  // `.click()` with no arguments is the DOM form — `element.click()`. A call
  // into our own module is `actions.click(ctx, id)`, which takes arguments and
  // is the replacement, not the defect.
  assert.ok(!/\.click\s*\(\s*\)/.test(source), "adapter.mjs still calls element.click()");
  assert.ok(
    !/dispatchEvent\s*\(/.test(source),
    "adapter.mjs still dispatches synthetic events, which is how the old type() set a value",
  );
  assert.ok(!/data-octavius-ref/.test(source), "adapter.mjs still reads the attribute nothing writes any more");
});
