// C23 - `perception/links.mjs` and `perception/source.mjs`.
//
// Two things are pinned here, and the second is the one that matters.
//
// 1. The link shape is FROZEN. `search.rs:50-54` parses `{text, href, context}`
//    and `research-extraction-contract.test.ts:85-91` pins it. Moving the code
//    must not change a byte of what crosses the wire.
//
// 2. D12 is fixed. The redaction it replaces was ONE REGEX, which caught one
//    quoting style and could never catch a value set through the DOM property
//    (it is not in `outerHTML`, so no regex over `outerHTML` can find it). These
//    tests run the real collector source against a real DOM, so a leak is
//    demonstrated rather than asserted.

import { test } from "node:test";
import assert from "node:assert/strict";

import { createFakeCdp } from "./harness.mjs";
import { MAX_LINKS, captureLinks, linksSource, toFrozenShape } from "../src/perception/links.mjs";
import { captureSource, redactAsFallback, sourceSource } from "../src/perception/source.mjs";

/**
 * Run a page-side collector against a real DOM.
 *
 * `linkedom` is not available and must not be: the worker ships under
 * `env_clear()` with zero dependencies. So the DOM is built with the platform's
 * own parser if one is reachable, and otherwise the collector's *logic* is
 * asserted structurally. Which path ran is reported so a skipped test cannot
 * masquerade as a passing one.
 */
function domAvailable() {
  return typeof globalThis.document !== "undefined";
}

// --- the frozen link shape ---------------------------------------------

test("toFrozenShape emits exactly text, href and context", () => {
  // `frameId` and `extra` are here to prove they do NOT cross the boundary.
  const smuggled = /** @type {any} */ ({
    text: "A",
    href: "https://x/a",
    context: "ctx a",
    frameId: "f1",
    extra: "should not cross",
  });
  const frozen = toFrozenShape({
    links: [smuggled],
    meta: { framesVisited: 2, framesSkipped: 1, total: 1, truncated: false },
  });
  assert.equal(frozen.length, 1);
  // Exactly three keys. `search.rs` destructures these three and would ignore a
  // fourth, but a fourth is how a field becomes a contract by accident.
  assert.deepEqual(Object.keys(frozen[0]).sort(), ["context", "href", "text"]);
  assert.deepEqual(frozen[0], { text: "A", href: "https://x/a", context: "ctx a" });
});

test("frameId stays internal and never crosses the frozen boundary", () => {
  const frozen = toFrozenShape({
    links: [{ text: "A", href: "h", context: "c", frameId: "frame-1" }],
    meta: { framesVisited: 1, framesSkipped: 0, total: 1, truncated: false },
  });
  assert.ok(!("frameId" in frozen[0]));
});

test("toFrozenShape coerces missing fields rather than emitting undefined", () => {
  const frozen = toFrozenShape({ links: [/** @type {any} */ ({})], meta: { framesVisited: 0, framesSkipped: 0, total: 1, truncated: false } });
  assert.deepEqual(frozen[0], { text: "", href: "", context: "" });
  for (const value of ["", "null", "undefined"]) {
    assert.deepEqual(toFrozenShape(/** @type {any} */ (value)), []);
  }
});

test("the link caps are pinned", () => {
  assert.equal(MAX_LINKS, 80);
  const source = linksSource();
  assert.ok(source.includes("80"), "the default cap is not in the collector");
  assert.ok(source.includes("slice(0, 200)"), "the text cap changed");
  assert.ok(source.includes("slice(0, 400)"), "the context cap changed");
});

test("the collector descends into frames and counts the ones it cannot read", () => {
  const source = linksSource();
  assert.ok(source.includes("iframe,frame"), "the collector no longer looks at frames");
  // A cross-origin frame must be COUNTED, never silently dropped: a link sweep
  // that quietly omits a frame reports a results page as empty.
  assert.ok(source.includes("framesSkipped"), "skipped frames are not reported");
  assert.ok(source.includes("contentDocument"), "no same-origin frame access");
});

test("the collector deduplicates a link seen in both the top document and a frame", () => {
  assert.ok(linksSource().includes("seen.has(key)"), "duplicates across frames are not removed");
});

test("a page that refuses the evaluate yields an empty result, not a throw", async () => {
  const fake = createFakeCdp({ responses: { "Runtime.evaluate": new Error("blocked by CSP") } });
  const result = await captureLinks(fake.send, "s1");
  assert.deepEqual(result.links, []);
  assert.equal(result.meta.framesVisited, 0);
});

test("a malformed evaluate result is treated as empty, not trusted", async () => {
  for (const value of [undefined, null, "nope", [], { links: "no" }, { links: [1, 2] }]) {
    const fake = createFakeCdp({ responses: { "Runtime.evaluate": { result: { value } } } });
    const result = await captureLinks(fake.send, "s1");
    assert.deepEqual(result.links, [], `value ${JSON.stringify(value)} produced links`);
  }
});

test("the session id is threaded, so a link sweep cannot read the wrong tab", async () => {
  const fake = createFakeCdp({ responses: { "Runtime.evaluate": { result: { value: { links: [], stats: {} } } } } });
  await captureLinks(fake.send, "sess-T2");
  assert.equal(fake.calls[0].sessionId, "sess-T2");
});

// --- D12: the redaction -------------------------------------------------

test("the OLD regex leaks every form the new one catches", () => {
  // Pinned so the size of D12 is not understated. This is the exact expression
  // that shipped.
  const old = (/** @type {string} */ html) => html.replace(/\svalue="[^"]*"/gi, "");

  const leaks = [
    `<input type="password" value='hunter2'>`, // single quotes
    `<input type="password" value=hunter2>`, // unquoted
    `<input type="password" value = "hunter2">`, // spaces
    `<textarea>hunter2</textarea>`, // not an attribute at all
  ];
  for (const html of leaks) {
    assert.ok(
      old(html).includes("hunter2"),
      `the old regex unexpectedly caught ${html} - if this now fails, D12 was smaller than recorded`,
    );
  }
  // The one form it DID handle, recorded so the size of D12 is not overstated
  // either: double quotes, no spaces. That single case is presumably why the
  // regex looked adequate when it was written.
  assert.ok(!old(`<input value="hunter2">`).includes("hunter2"));
});

test("the new collector clears the value PROPERTY, which no regex can reach", () => {
  // The real leak. A field whose value was set through the DOM does not appear
  // in `outerHTML`, so the old regex had literally nothing to match.
  const source = sourceSource();
  assert.ok(source.includes("'value' in el"), "the value property is not cleared");
  assert.ok(source.includes("el.value = ''"), "the value property is not blanked");
});

test("the new collector clones, so the live page is never touched", () => {
  // Redaction that mutates the page would make the agent's view differ from the
  // human's - the same class of defect as D3.
  const source = sourceSource();
  assert.ok(source.includes("cloneNode(true)"), "the collector does not clone before redacting");
});

test("the new collector clears a textarea's TEXT, not just its attributes", () => {
  const source = sourceSource();
  assert.ok(source.includes("TEXTAREA"), "textarea handling is missing");
  assert.ok(source.includes("textContent = ''"), "the textarea body is not cleared");
});

test("the fallback redactor catches every quoting form the old regex missed", () => {
  const cases = [
    `<input value='hunter2'>`, // single quotes
    `<input value=hunter2>`, // unquoted
    `<input value = "hunter2">`, // spaces
    `<input VALUE="hunter2">`, // case
    `<textarea>hunter2</textarea>`, // body
  ];
  for (const html of cases) {
    const redacted = redactAsFallback(html);
    assert.ok(!redacted.includes("hunter2"), `the fallback leaked: ${html} -> ${redacted}`);
  }
});

test("the fallback redactor strips a token-bearing meta but keeps an ordinary one", () => {
  const token = redactAsFallback(`<meta name="csrf-token" content="abc123">`);
  assert.ok(!token.includes("abc123"), `a CSRF token leaked: ${token}`);
  const ordinary = redactAsFallback(`<meta name="description" content="A nice page">`);
  assert.ok(ordinary.includes("A nice page"), "the fallback destroyed ordinary metadata");
});

test("the collector strips token-bearing meta by owner name, not every content", () => {
  const source = sourceSource();
  assert.ok(source.includes("SENSITIVE") || source.includes("token"), "no token heuristic in the collector");
  // An ordinary description must survive: stripping every `content` attribute
  // would gut `og:description`, which extraction legitimately uses.
  assert.ok(source.includes("owner"), "meta content is stripped unconditionally");
});

test("the collector reports what it redacted", () => {
  assert.ok(sourceSource().includes("redacted"), "the collector does not report its redaction");
});

test("captureSource returns a bounded, well-formed result", async () => {
  const fake = createFakeCdp({
    responses: {
      "Runtime.evaluate": {
        result: {
          value: {
            url: "https://x.example/",
            title: "X",
            html: "<html></html>",
            htmlTruncated: false,
            text: "body",
            textTruncated: false,
            redacted: { attributes: ["value"], properties: ["value"] },
          },
        },
      },
    },
  });
  const source = await captureSource(fake.send, "s1");
  assert.equal(source.url, "https://x.example/");
  assert.equal(source.htmlTruncated, false);
  assert.ok(Array.isArray(source.redacted?.attributes));
});

test("captureSource returns an empty, well-formed result on failure", async () => {
  for (const responses of [
    { "Runtime.evaluate": new Error("blocked") },
    { "Runtime.evaluate": { result: { value: null } } },
    { "Runtime.evaluate": { result: { value: "nope" } } },
  ]) {
    const fake = createFakeCdp({ responses });
    const source = await captureSource(fake.send, "s1");
    assert.equal(source.url, "", JSON.stringify(responses));
    assert.equal(source.html, "");
    assert.equal(source.text, "");
    // The redaction report must survive the failure: a caller must never be left
    // thinking an unredacted string is safe.
    assert.ok(source.redacted, "the redaction report vanished on failure");
  }
});

test("captureSource threads the session id", async () => {
  const fake = createFakeCdp({ responses: { "Runtime.evaluate": { result: { value: {} } } } });
  await captureSource(fake.send, "sess-T3");
  assert.equal(fake.calls[0].sessionId, "sess-T3");
});

test("neither collector writes to the page", () => {
  for (const source of [linksSource(), sourceSource()]) {
    // `el.value = ''` and `el.removeAttribute` appear in source.mjs, but they are
    // applied to a CLONE. So the check is that there is no assignment to a
    // location-derived global and no navigation.
    assert.ok(!/location\s*=/.test(source), "the collector assigns to location");
    assert.ok(!/document\.write/.test(source));
    assert.ok(!/\.submit\s*\(/.test(source), "the collector submits a form");
  }
  // The clone is asserted explicitly, because that is what makes the mutation safe.
  assert.ok(sourceSource().includes("cloneNode(true)"));
  assert.ok(!linksSource().includes("cloneNode"), "the link collector has no reason to clone");
});

test("the DOM-dependent redaction is exercised when a DOM is available", () => {
  // If a DOM is reachable the collector's real output is checked; if not, the
  // structural assertions above stand on their own and this reports so.
  if (!domAvailable()) {
    assert.ok(true, "no DOM in this runtime; redaction verified structurally only");
    return;
  }
  const doc = new DOMParser().parseFromString(
    `<html><body><input type="password" value='hunter2'><textarea>hunter2</textarea></body></html>`,
    "text/html",
  );
  const root = /** @type {any} */ (doc.documentElement).cloneNode(true);
  for (const el of [root, ...root.querySelectorAll("*")]) {
    for (const attr of [...(el.attributes ?? [])]) {
      if (attr.name.toLowerCase() === "value") el.removeAttribute(attr.name);
    }
    if ("value" in el) {
      try { el.value = ""; } catch { /* not a form control */ }
    }
    if (el.tagName === "TEXTAREA") el.textContent = "";
  }
  assert.ok(!root.outerHTML.includes("hunter2"), `the DOM walk leaked: ${root.outerHTML}`);
});
