// Cross-language protocol parity: the worker's dispatch table and Rust's
// `WorkerRequest` enum must agree, tag for tag.
//
// Today that parity rests on Rust-side serde round-trips (`protocol.rs:195-304`)
// plus one hardcoded `"1.1"` string match in `agent-x-runtime-drift.test.ts`.
// Neither side would notice if the other grew or lost a command. D7 calls
// `WorkerRequest` "a spec no code obeys"; this test is what makes it obeyed.
//
// Both files are parsed as source. Nothing is executed across the language
// boundary.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const WORKER_INDEX = new URL("../src/index.mjs", import.meta.url);
const RUST_PROTOCOL = new URL(
  "../../../apps/desktop/src-tauri/src/browser/protocol.rs",
  import.meta.url,
);

/**
 * Strip comments so a JSDoc line like ``if (t === "…")`` cannot be mistaken for
 * a real dispatch arm — it was, and it inflated the worker's tag count by one.
 * @param {string} source
 * @returns {string}
 */
function stripComments(/** @type {string} */ source) {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/^[ \t]*\/\/.*$/gm, "");
}

/** Tags the worker's `handle()` dispatches on: `if (t === "…")`. */
function workerTags(/** @type {string} */ source) {
  const code = stripComments(source);
  const explicit = [...code.matchAll(/if\s*\(\s*t\s*===\s*"([^"]+)"/g)].map(
    (m) => /** @type {string} */ (m[1]),
  );
  // The eleven v1.2 actuation commands are dispatched from a named array so
  // this test can read them. A regex over `t === "…"` cannot see them, and
  // silently under-reporting the worker's surface would make the parity check
  // meaningless.
  const arrayLiteral = /const V1_2_ACTIONS = \[([\s\S]*?)\]/.exec(code)?.[1] ?? "";
  const grouped = [...arrayLiteral.matchAll(/"([^"]+)"/g)].map((m) => /** @type {string} */ (m[1]));
  return [...explicit, ...grouped];
}

/**
 * Tags Rust's `WorkerRequest` declares: `#[serde(rename = "…")]` on a VARIANT.
 *
 * Anchored to exactly four spaces of indent followed by an uppercase variant
 * name, so a *field* rename (`#[serde(rename = "ref")]` on `element_ref`, which is
 * eight spaces in) is not mistaken for a variant. A looser regex silently
 * counted those and reported duplicate `ref` tags.
 */
function rustTags(/** @type {string} */ source) {
  return [
    ...source.matchAll(/^ {4}#\[serde\(rename = "([^"]+)"\)\]\r?\n {4}[A-Z]\w*/gm),
  ].map((m) => /** @type {string} */ (m[1]));
}

const worker = workerTags(readFileSync(WORKER_INDEX, "utf8"));
const rust = rustTags(readFileSync(RUST_PROTOCOL, "utf8"));

test("every worker dispatch tag has a Rust WorkerRequest variant", () => {
  // The one-way invariant that must hold at ALL times: the worker must never
  // dispatch a command Rust cannot parse, because such a frame is silently
  // dropped and Rust's blocking `read_line` waits forever (D7).
  //
  // The reverse direction is a *declared* gap until C9 adds the worker arms —
  // see "the exact set of commands the worker cannot yet dispatch is known".
  const workerOnly = worker.filter((tag) => !rust.includes(tag));
  assert.deepEqual(
    workerOnly,
    [],
    `worker-only: ${workerOnly.join(", ") || "none"}`,
  );
});

test("no duplicate dispatch tags on either side", () => {
  assert.equal(new Set(worker).size, worker.length, "worker has duplicate tags");
  assert.equal(new Set(rust).size, rust.length, "rust has duplicate tags");
});

test("the worker and Rust now carry the same 37 tags", () => {
  // 24 v1.1 + the 12 v1.2 additions = 36, plus `input.point`, the read-only
  // screen-space probe the ghost cursor needs (it was 36 before the cursor was
  // actually wired; the count is asserted rather than derived so that adding a
  // command on one side only is a failure, not a silent drift).
  assert.equal(worker.length, 37, `expected 37 worker tags, got ${worker.length}`);
  assert.equal(rust.length, 37, `expected 37 Rust variants, got ${rust.length}`);
  assert.deepEqual([...worker].sort(), [...rust].sort(), "the two dispatch surfaces differ");
});

test("input.point is read-only: it is not an input command", () => {
  // The whole value of the probe is that it resolves a box without touching
  // anything, so Rust can move the cursor first and the click second. If this
  // command ever appears in a list of things that actuate input, the two-phase
  // cursor path silently becomes a double-actuation.
  const runtime = readFileSync(
    new URL("../../../apps/desktop/src-tauri/src/browser/runtime.rs", import.meta.url),
    "utf8",
  );
  const lockout = /const OWNERSHIP_LOCKOUT_ACTIONS: &\[&str\] = &\[([\s\S]*?)\];/.exec(runtime)?.[1] ?? "";
  const refTaking = /const REF_TAKING_ACTIONS: &\[&str\] = &\[([\s\S]*?)\];/.exec(runtime)?.[1] ?? "";
  for (const [name, block] of [["lockout", lockout], ["ref-taking", refTaking]]) {
    assert.ok(
      !block.includes('"input.point"'),
      `input.point must not be in the ${name} list - it actuates nothing`,
    );
  }
});

test("no command is missing from either side", () => {
  const rustOnly = rust.filter((tag) => !worker.includes(tag));
  const workerOnly = worker.filter((tag) => !rust.includes(tag));
  assert.deepEqual(rustOnly, [], "declared in Rust but not dispatched by the worker");
  assert.deepEqual(workerOnly, [], "dispatched by the worker but not declared in Rust");
});

test("the worker dispatches nothing Rust has no variant for", () => {
  const workerOnly = worker.filter((tag) => !rust.includes(tag));
  assert.deepEqual(
    workerOnly,
    [],
    `the worker dispatches commands Rust cannot parse: ${workerOnly.join(", ")}`,
  );
});

test("PROTOCOL_VERSION agrees between the worker and Rust", () => {
  const index = readFileSync(WORKER_INDEX, "utf8");
  const workerVersion = /const protocolVersion\s*=\s*"([^"]+)"/.exec(index)?.[1];
  const rustVersion = /PROTOCOL_VERSION:\s*&str\s*=\s*"([^"]+)"/.exec(
    readFileSync(RUST_PROTOCOL, "utf8"),
  )?.[1];
  assert.ok(workerVersion, "worker protocolVersion literal not found in index.mjs");
  assert.ok(rustVersion, "PROTOCOL_VERSION literal not found in protocol.rs");
  assert.equal(
    workerVersion,
    rustVersion,
    "protocol version drift between the worker and Rust",
  );
  assert.equal(workerVersion, "1.2");
});

test("PROTOCOL_VERSION is declared in exactly one place in Rust", () => {
  // `runtime.rs:8` used to hold a second, private copy of the same constant
  // that one of its own modules already shipped. C5 deleted the copy, so
  // `protocol.rs` is now the single source of truth. This test fails if anyone
  // reintroduces a duplicate.
  const runtime = readFileSync(
    new URL("../../../apps/desktop/src-tauri/src/browser/runtime.rs", import.meta.url),
    "utf8",
  );
  // Anchored to a line start: `runtime.rs` still *mentions* the removed
  // declaration in a doc comment, and a bare substring match would trip on it.
  assert.doesNotMatch(
    runtime,
    /^const PROTOCOL_VERSION/m,
    "runtime.rs must import PROTOCOL_VERSION from protocol.rs, not redeclare it",
  );
  assert.match(
    runtime,
    /use super::protocol::PROTOCOL_VERSION/,
    "runtime.rs should import the single source of truth",
  );
  // …and `protocol.rs` is the only file that declares it.
  const module = readFileSync(
    new URL("../../../apps/desktop/src-tauri/src/browser/mod.rs", import.meta.url),
    "utf8",
  );
  const declared = [...module.matchAll(/pub mod (\w+);/g)].map((m) => /** @type {string} */ (m[1]));
  const holders = declared.filter((name) => {
    // A Rust module is either `name.rs` or a `name/` directory containing
    // `mod.rs`. `browser/perception/` is the latter, and reading only `name.rs`
    // threw here the moment Phase 5 added it — which is exactly how a test stops
    // testing anything: it breaks, gets noticed, and the fix is to make it
    // silently tolerant of the case it should have been checking.
    for (const candidate of [`${name}.rs`, `${name}/mod.rs`]) {
      let source = "";
      try {
        source = readFileSync(
          new URL(`../../../apps/desktop/src-tauri/src/browser/${candidate}`, import.meta.url),
          "utf8",
        );
      } catch {
        continue;
      }
      if (/^pub const PROTOCOL_VERSION/m.test(source)) return true;
    }
    return false;
  });
  assert.deepEqual(holders, ["protocol"], "PROTOCOL_VERSION must be declared once, in protocol.rs");

  // The scan must have actually visited the modules, or an empty `declared`
  // would make the assertion above pass vacuously.
  assert.ok(declared.length >= 8, `only ${declared.length} modules found in browser/mod.rs`);
  assert.ok(declared.includes("perception"), "the perception module is not registered in browser/mod.rs");
});

test("every mutating input command is dispatched by the worker", () => {
  // The ownership lockout in Rust (runtime.rs:332-347) enumerates the mutating
  // commands. Each must be a real worker tag or the lockout is theatre.
  const mustExist = [
    "input.click",
    "input.type",
    "input.press",
    "input.scroll",
    "download.request",
  ];
  for (const tag of mustExist) {
    assert.ok(worker.includes(tag), `worker does not dispatch ${tag}`);
  }
});

test("Rust type_tag() covers exactly the declared variants", () => {
  const source = readFileSync(RUST_PROTOCOL, "utf8");
  const body = /pub fn type_tag\(&self\)\s*->\s*&'static str\s*\{([\s\S]*?)\n    \}/.exec(
    source,
  )?.[1];
  assert.ok(body, "type_tag() body not found");
  const mapped = [...body.matchAll(/=>\s*"([^"]+)"/g)].map((m) => /** @type {string} */ (m[1]));
  assert.deepEqual([...mapped].sort(), [...rust].sort());
  // Every v1.2 variant is present, not just the v1.1 ones.
  for (const tag of ["page.perceive", "input.act", "input.drag", "input.keyboard"]) {
    assert.ok(mapped.includes(tag), `type_tag() is missing ${tag}`);
  }
});

/**
 * `hello.ok` advertises informal capability *group names*, not command tags.
 * This map is the explicit contract between the two vocabularies.
 * @type {Record<string, string[]>}
 */
const CAPABILITY_TAGS = {
  navigate: ["page.navigate", "page.back", "page.forward", "page.reload"],
  observe: ["page.observe"],
  links: ["page.links"],
  source: ["page.source"],
  click: ["input.click"],
  type: ["input.type"],
  press: ["input.press"],
  scroll: ["input.scroll"],
  tabs: ["tab.create", "tab.list", "tab.switch", "tab.close"],
  download: ["download.request", "download.status"],
  takeover: ["session.take_control"],
  pause: ["session.pause"],
  resume: ["session.resume"],
  status: ["session.status", "session.close"],
  // Every v1.2 capability, mapped to the command that carries it. C9 added the
  // worker arms, so the map is complete again.
  perceive: ["page.perceive"],
  act: ["input.act"],
  doubleClick: ["input.doubleClick"],
  hover: ["input.hover"],
  select: ["input.select"],
  check: ["input.check"],
  radio: ["input.radio"],
  slider: ["input.slider"],
  setDate: ["input.setDate"],
  upload: ["input.upload"],
  drag: ["input.drag"],
  keyboard: ["input.keyboard"],
};

/** @returns {string[]} the capability names in `hello.ok` */
function advertisedCapabilities() {
  const code = stripComments(readFileSync(WORKER_INDEX, "utf8"));
  // Phase 1 (C9) lifted the list out of the `hello.ok` call site into a named
  // `CAPABILITIES` constant, so read it from there.
  const literal = /const CAPABILITIES = \[([\s\S]*?)\]/.exec(code)?.[1] ?? "";
  return [...literal.matchAll(/"([^"]+)"/g)].map((m) => /** @type {string} */ (m[1]));
}

test("every advertised capability maps to at least one dispatched command", () => {
  for (const cap of advertisedCapabilities()) {
    const tags = CAPABILITY_TAGS[cap];
    assert.ok(tags, `hello.ok advertises "${cap}" but the capability map has no entry for it`);
    for (const tag of tags) {
      assert.ok(worker.includes(tag), `capability "${cap}" maps to ${tag}, which the worker does not dispatch`);
      assert.ok(rust.includes(tag), `capability "${cap}" maps to ${tag}, which Rust has no variant for`);
    }
  }
});

test("every capability mapping entry is reachable from a real command", () => {
  for (const [cap, tags] of Object.entries(CAPABILITY_TAGS)) {
    for (const tag of tags) {
      assert.ok(
        worker.includes(tag),
        `capability map lists "${cap}" -> ${tag}, which does not exist`,
      );
    }
  }
});

test("hello.ok advertises source and links — the C9 defect is closed", () => {
  // Both commands have always been dispatched, but neither was advertised, so a
  // capability-gating caller had no way to learn they existed. Now fixed; this
  // test fails if the omission ever returns.
  const caps = advertisedCapabilities();
  assert.ok(worker.includes("page.source"));
  assert.ok(worker.includes("page.links"));
  assert.ok(caps.includes("source"), "hello.ok must advertise source");
  assert.ok(caps.includes("links"), "hello.ok must advertise links");
});
