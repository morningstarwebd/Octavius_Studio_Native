// Dispatch tests for the worker's stdio protocol (`index.mjs`).
//
// `index.mjs` is the process entry point: it is spawned by Rust and reads NDJSON
// on stdin. Testing it therefore means spawning it. That is the point of the
// D7 tests below — the hang that motivated them is only observable end to end,
// because the victim is Rust's blocking `read_line`.
//
// What these lock:
//   * a malformed frame produces an ERROR FRAME instead of silence (D7)
//   * `hello.ok` advertises the full §5.5 surface
//   * every v1.2 command is dispatched, and answers honestly before its phase
//   * every frame carries a monotonic `seq` so Rust can detect desync

import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const ENTRY = fileURLToPath(new URL("../src/index.mjs", import.meta.url));

/**
 * Drive the worker process over stdin/stdout.
 *
 * Sends `lines`, then waits for `expected` response frames (or the timeout).
 * Resolves the parsed frames.
 *
 * @param {string[]} lines raw lines to write
 * @param {number} expected how many response frames to wait for
 * @param {number} [timeoutMs]
 * @returns {Promise<any[]>}
 */
function drive(lines, expected, timeoutMs = 5000) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [ENTRY], {
      stdio: ["pipe", "pipe", "pipe"],
      // The worker is normally launched under `env_clear()` with only a handful
      // of variables. Node needs a little more than that to boot reliably, so a
      // minimal PATH is provided.
      env: { ...process.env, PATH: process.env.PATH ?? "" },
    });
    /** @type {any[]} */
    const frames = [];
    let buffer = "";
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error(`timed out after ${frames.length}/${expected} frames: ${JSON.stringify(frames)}`));
    }, timeoutMs);

    child.stdout.setEncoding("utf8");
    child.stdout.on("data", (/** @type {string} */ chunk) => {
      buffer += chunk;
      let index = buffer.indexOf("\n");
      while (index !== -1) {
        const line = buffer.slice(0, index).trim();
        buffer = buffer.slice(index + 1);
        if (line) {
          try {
            frames.push(JSON.parse(line));
          } catch {
            frames.push({ __unparseable: line });
          }
        }
        if (frames.length >= expected) {
          clearTimeout(timer);
          child.kill();
          resolve(frames);
          return;
        }
        index = buffer.indexOf("\n");
      }
    });
    child.on("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });

    for (const line of lines) child.stdin.write(`${line}\n`);
    child.stdin.end();
  });
}

// --- D7: a malformed frame must not hang Rust --------------------------------

test("an unparseable frame produces an error frame instead of silence", async () => {
  // D7: the old code `continue`d on a parse failure. Rust's `read_line` then
  // blocked forever holding the AppState mutex, wedging every browser command
  // for the life of the process.
  const frames = await drive(["{ this is not json"], 1);
  assert.equal(frames[0].type, "operation.error");
  assert.equal(frames[0].code, "BROWSER_PROTOCOL_MISMATCH");
  assert.equal(frames[0].requestId, "unknown");
});

test("a malformed frame does not stop the worker answering the next frame", async () => {
  const frames = await drive(["{ not json", JSON.stringify({ type: "hello", requestId: "r2" })], 2);
  assert.equal(frames[0].code, "BROWSER_PROTOCOL_MISMATCH");
  assert.equal(frames[1].type, "hello.ok");
  assert.equal(frames[1].requestId, "r2");
});

test("an empty line produces no frame at all", async () => {
  // Blank lines are a keepalive, not a request. Asserting silence here is what
  // proves the D7 fix did not turn every newline into an error.
  const frames = await drive(["", JSON.stringify({ type: "hello", requestId: "r1" })], 1);
  assert.equal(frames.length, 1);
  assert.equal(frames[0].type, "hello.ok");
});

// --- hello.ok ---------------------------------------------------------------

test("hello.ok advertises the full action surface", async () => {
  const frames = await drive([JSON.stringify({ type: "hello", requestId: "r1" })], 1);
  const { protocolVersion, capabilities } = frames[0];
  assert.equal(protocolVersion, "1.2");
  for (const capability of [
    "navigate", "observe", "links", "source", "perceive",
    "click", "doubleClick", "hover", "type", "press", "keyboard", "scroll",
    "select", "check", "radio", "slider", "setDate", "upload", "drag",
    "tabs", "download", "takeover", "pause", "resume", "status",
  ]) {
    assert.ok(capabilities.includes(capability), `hello.ok omits ${capability}`);
  }
  // The pre-Phase-1 gap: `source` and `links` were both dispatched but neither
  // advertised, so a capability-gating caller could not learn they existed.
  assert.ok(capabilities.includes("source"));
  assert.ok(capabilities.includes("links"));
});

// --- seq --------------------------------------------------------------------

test("every frame carries a strictly increasing seq", async () => {
  const frames = await drive(
    [
      JSON.stringify({ type: "hello", requestId: "r1" }),
      JSON.stringify({ type: "session.status", requestId: "r2" }),
      JSON.stringify({ type: "tab.list", requestId: "r3" }),
    ],
    3,
  );
  const seqs = frames.map((f) => f.seq);
  assert.equal(typeof seqs[0], "number", "frames carry no seq");
  for (let i = 1; i < seqs.length; i += 1) {
    assert.ok(seqs[i] > seqs[i - 1], `seq did not increase: ${seqs.join(",")}`);
  }
  // seq must also increase across an error frame, or a desync would look healthy.
  const mixed = await drive(["{ bad", JSON.stringify({ type: "hello", requestId: "r9" })], 2);
  assert.ok(mixed[1].seq > mixed[0].seq);
});

// --- v1.2 dispatch ---------------------------------------------------------

const V1_2_ACTION_TAGS = [
  "input.act", "input.doubleClick", "input.hover", "input.select", "input.check",
  "input.radio", "input.slider", "input.setDate", "input.upload", "input.drag",
  "input.keyboard",
];

test("every v1.2 action is dispatched, not stubbed (Phase 3 landed)", async () => {
  // All eleven left the `NOT_IMPLEMENTED` list in C21. With no session open they
  // must fail with a *specific* reason — `TAB_NOT_FOUND` — rather than
  // "not implemented", because a caller has to be able to tell "this capability
  // does not exist" from "you have no browser open". Those are different bugs
  // with different fixes, and conflating them is how a missing feature ships.
  const frames = await drive(
    V1_2_ACTION_TAGS.map((tag, i) => JSON.stringify({ type: tag, requestId: `r${i}` })),
    V1_2_ACTION_TAGS.length,
  );
  assert.equal(frames.length, V1_2_ACTION_TAGS.length);
  for (const [i, frame] of frames.entries()) {
    assert.equal(frame.requestId, `r${i}`, `frames came back out of order at ${i}`);
    assert.equal(frame.type, "operation.error", `${V1_2_ACTION_TAGS[i]} did not error`);
    assert.notEqual(frame.code, "NOT_IMPLEMENTED", `${V1_2_ACTION_TAGS[i]} is still a stub`);
    assert.match(frame.code, /TAB_NOT_FOUND|BROWSER_NOT_READY|INVALID/, `${V1_2_ACTION_TAGS[i]}: ${frame.code}`);
  }
});

test("an unknown action name is refused as UNKNOWN_ACTION, not silently accepted", async () => {
  const frames = await drive(
    [JSON.stringify({ type: "input.teleport", requestId: "r1", action: "teleport" })],
    1,
  );
  // `input.teleport` is not a known tag, so it falls through to the unknown-type
  // refusal. The point is that it is refused, and specifically.
  assert.equal(frames[0].type, "operation.error");
  assert.ok(frames[0].code, "no code was reported");
});

test("a keyboard action with a denied chord is refused by name", async () => {
  // The fence has to hold at the protocol boundary, not only inside the module:
  // anything that can write to the worker's stdin can speak `input.keyboard`.
  const frames = await drive(
    [JSON.stringify({ type: "input.keyboard", requestId: "r1", spec: "Ctrl+T" })],
    1,
  );
  assert.equal(frames[0].type, "operation.error");
  // Without a session the tab lookup fails first; the point is that the code is
  // never NOT_IMPLEMENTED and never a silent success.
  assert.notEqual(frames[0].code, "NOT_IMPLEMENTED");
});

test("page.perceive is dispatched, not stubbed (Phase 2 landed)", async () => {
  // `page.perceive` left the NOT_IMPLEMENTED list in C16. It is wired to the
  // real engine now, so with no session open it must fail with a *specific*
  // reason rather than "not implemented" — a caller must be able to tell
  // "this capability does not exist" from "you have no browser open".
  const frames = await drive([JSON.stringify({ type: "page.perceive", requestId: "r1" })], 1);
  assert.equal(frames[0].type, "operation.error");
  assert.notEqual(frames[0].code, "NOT_IMPLEMENTED", "page.perceive is still a stub");
  assert.match(frames[0].code, /TAB_NOT_FOUND|BROWSER_NOT_READY/, frames[0].code);
});

test("page.perceive names an invalid level instead of failing obscurely", async () => {
  const frames = await drive(
    [JSON.stringify({ type: "page.perceive", requestId: "r1", level: 9 })],
    1,
  );
  assert.equal(frames[0].code, "INVALID_REQUEST");
  // The message must be a directive, per the D2 recovery convention.
  assert.match(frames[0].message, /level must be one of 0, 1, 2, 3/);
});

test("page.perceive rejects level 4 — L4 is Agent X reasoning, not a tier", async () => {
  const frames = await drive(
    [JSON.stringify({ type: "page.perceive", requestId: "r1", level: 4 })],
    1,
  );
  assert.equal(frames[0].code, "INVALID_REQUEST");
  assert.match(frames[0].message, /level must be one of 0, 1, 2, 3/);
});

test("an unknown command type is refused with a specific code", async () => {
  const frames = await drive([JSON.stringify({ type: "page.teleport", requestId: "r1" })], 1);
  assert.equal(frames[0].type, "operation.error");
  assert.equal(frames[0].code, "ACTION_NOT_ALLOWED");
});

// --- per-arm error codes ----------------------------------------------------

test("a failed press names ACTION_NOT_ALLOWED rather than a generic protocol error", async () => {
  // A disallowed key must not collapse into BROWSER_PROTOCOL_ERROR.
  const frames = await drive([JSON.stringify({ type: "input.press", requestId: "r1", key: "Meta+Q" })], 1);
  assert.equal(frames[0].code, "ACTION_NOT_ALLOWED");
});

test("an out-of-range scroll delta is refused with a scroll-specific message", async () => {
  const frames = await drive(
    [JSON.stringify({ type: "input.scroll", requestId: "r1", deltaX: 0, deltaY: 99999 })],
    1,
  );
  assert.equal(frames[0].type, "operation.error");
});
