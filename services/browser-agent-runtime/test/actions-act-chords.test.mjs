// C21 - the keyboard fence is mirrored between Rust and the worker, and asserted
// EQUAL.
//
// `chord_policy.rs` states why there are two copies: the worker's stdin is
// reachable by anything that can write to it, so Rust is the outer fence and the
// worker is defence-in-depth. Two copies of one fence drift unless a test reads
// the Rust source and compares. This file is that test.
//
// It deliberately parses the Rust source rather than importing a JSON artefact,
// because an artefact is a third copy that can drift from both.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import {
  CHORD_ALLOWLIST,
  DENIED_BROWSER_CHROME,
  PRESS_ALLOWLIST,
  evaluateKey,
  isFunctionKey,
  normaliseSpec,
} from "../src/actions/act.mjs";

const RUST = readFileSync(
  new URL("../../../apps/desktop/src-tauri/src/browser/chord_policy.rs", import.meta.url),
  "utf8",
);

/**
 * Read a `&[&str]` constant out of the Rust source.
 * @param {string} name
 * @returns {string[]}
 */
function rustList(name) {
  const start = RUST.indexOf(`pub const ${name}: &[&str] = &[`);
  assert.notEqual(start, -1, `${name} not found in chord_policy.rs`);
  const open = RUST.indexOf("[", start);
  const close = RUST.indexOf("];", open);
  assert.notEqual(close, -1, `${name} is not terminated`);
  return [...RUST.slice(open + 1, close).matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

/** @param {readonly string[]} list */
const norm = (list) => [...list].map(normaliseSpec).sort();

// --- the mirror ---------------------------------------------------------

test("PRESS_ALLOWLIST mirrors ALLOWED_SINGLE_KEYS exactly", () => {
  assert.deepEqual(norm(PRESS_ALLOWLIST), norm(rustList("ALLOWED_SINGLE_KEYS")));
});

test("CHORD_ALLOWLIST mirrors ALLOWED_CHORDS exactly", () => {
  assert.deepEqual(norm(CHORD_ALLOWLIST), norm(rustList("ALLOWED_CHORDS")));
});

test("DENIED_BROWSER_CHROME mirrors exactly", () => {
  assert.deepEqual(norm(DENIED_BROWSER_CHROME), norm(rustList("DENIED_BROWSER_CHROME")));
});

test("the Rust function-key range is F1-F12, and the worker agrees", () => {
  // `allowed_function_keys()` is derived in Rust as `(1..=12)`, so it is read
  // from the range expression rather than from an expanded list.
  assert.match(RUST, /\(1\.\.=12\)/, "the Rust function-key range changed; update the worker's mirror");
  for (let n = 1; n <= 12; n += 1) assert.equal(isFunctionKey(`F${n}`), true, `F${n}`);
  assert.equal(isFunctionKey("F0"), false);
  assert.equal(isFunctionKey("F13"), false);
});

test("neither list contains a browser-chrome shortcut", () => {
  // Independently of the mirror: a shortcut present in BOTH the allow-list and
  // the deny-list is a precedence trap waiting for someone to reorder the
  // checks. `F5` is the case that actually happened.
  const denied = new Set(norm(DENIED_BROWSER_CHROME));
  for (const key of [...PRESS_ALLOWLIST, ...CHORD_ALLOWLIST]) {
    assert.ok(!denied.has(normaliseSpec(key)), `${key} is in both the allow-list and the deny-list`);
  }
});

test("the deny-list is exactly the seven chrome shortcuts 5.6 names", () => {
  assert.deepEqual(norm(DENIED_BROWSER_CHROME), [
    "ctrl+l",
    "ctrl+n",
    "ctrl+shift+n",
    "ctrl+shift+t",
    "ctrl+t",
    "ctrl+w",
    "f5",
  ]);
});

test("the deny-list wins over the allow-list for every entry", () => {
  for (const spec of DENIED_BROWSER_CHROME) {
    assert.equal(evaluateKey(spec).ok, false, spec);
  }
});

test("Tab is allowed bare and as Shift+Tab, which is the whole point of both", () => {
  assert.equal(evaluateKey("Tab").ok, true);
  assert.equal(evaluateKey("Shift+Tab").ok, true);
});

test("the worker's refusal codes match the Rust Denial::code strings", () => {
  // Rust: `CHORD_DENIED_BROWSER_CHROME` and `KEY_NOT_ALLOWLISTED`.
  for (const spec of DENIED_BROWSER_CHROME) {
    assert.equal(/** @type {any} */ (evaluateKey(spec)).code, "CHORD_DENIED_BROWSER_CHROME", spec);
  }
  assert.equal(/** @type {any} */ (evaluateKey("Meta+Q")).code, "KEY_NOT_ALLOWLISTED");
  assert.ok(RUST.includes('"CHORD_DENIED_BROWSER_CHROME"'), "the Rust code string changed");
  assert.ok(RUST.includes('"KEY_NOT_ALLOWLISTED"'), "the Rust code string changed");
});

test("the allow-lists are frozen, so a stray push fails loudly", () => {
  assert.throws(() => /** @type {any} */ (PRESS_ALLOWLIST).push("Ctrl+Q"));
  assert.throws(() => /** @type {any} */ (CHORD_ALLOWLIST).push("Ctrl+Q"));
});
