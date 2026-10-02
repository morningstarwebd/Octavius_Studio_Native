// C29 - `browser-agent-client.ts`.
//
// Two defects this file pins, and the second is the one that mattered.
//
// 1. **The trust bug.** `observation()` wrote `trust: "untrusted-web-content"`
//    into a normaliser — a constant wearing the costume of a reading. It produced
//    the right answer for the wrong reason, and it would have kept producing it if
//    the worker had started sending `"trusted"`. D5 is precisely that regression,
//    and the editor was not checking at all, so the two halves of the guarantee
//    (Rust refusing a widened tag, the editor hardcoding it) disagreed.
//
// 2. **Elements passed by reference.** `elements: value.elements` meant a wire
//    element missing `enabled` became `undefined` in the model — and `undefined`
//    is falsy, so a control the browser never described was treated as *disabled*
//    and dropped from every affordance. A missing wire field became a behavioural
//    difference rather than a visible error.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const client = readFileSync(
	new URL("../src/features/browser-agent/browser-agent-client.ts", import.meta.url),
	"utf8",
);

test("trust is READ FROM THE WIRE, not hardcoded", () => {
	// The old line was `trust: "untrusted-web-content",` — a literal in a
	// normaliser. Asserting the literal is absent is what distinguishes "reads
	// the wire" from "mentions the string".
	assert.ok(
		!/trust:\s*"untrusted-web-content",/.test(client),
		"trust is still assigned as a bare literal in a normaliser",
	);
	assert.match(
		client,
		/trust:\s*value\.trust/,
		"the model normaliser does not read value.trust",
	);
});

test("a widened or missing trust tag fails CLOSED", () => {
	// The only safe direction for a field whose entire purpose is "do not obey
	// this" is to treat anything unexpected as untrusted.
	assert.match(
		client,
		/value\.trust\s*===\s*"untrusted-web-content"\s*\?/,
		"the trust check is not a closed comparison",
	);
	// Both branches must land on the same value, and the fallback must be the
	// untrusted one. Counted per expression rather than pattern-matched, because a
	// comment between the two branches is not evidence either way.
	const expressions = [...client.matchAll(/trust:\s*\n?\s*value\.trust([\s\S]{0,600}?)untrusted-web-content",/g)];
	assert.ok(expressions.length >= 2, `expected both normalisers to branch on the wire, found ${expressions.length}`);
	for (const [, body] of expressions) {
		assert.equal(
			(body.match(/"untrusted-web-content"/g) ?? []).length,
			2,
			`a trust expression does not resolve both branches to untrusted: ${body.slice(0, 160)}`,
		);
	}
});

test("elements are validated on arrival, not passed by reference", () => {
	assert.ok(
		!/elements:\s*value\.elements,/.test(client),
		"wire elements are still passed through by reference",
	);
	assert.match(client, /interactive: Array\.isArray\(value\.interactive\)/);
	// And there is a per-element normaliser that defaults each field.
	assert.match(client, /enabled: value\.enabled !== false/);
	assert.match(client, /visible: value\.visible !== false/);
});

test("a credential's value is dropped here regardless of what the wire claims", () => {
	// D12 exists because two subsystems disagreed about whether a field held a
	// secret. This is the last place that can say no, so it says no
	// unconditionally rather than trusting an upstream redaction.
	assert.match(
		client,
		/value:\s*blocksTyping\(credential\)\s*\?\s*null/,
		"the credential value strip is missing or conditional",
	);
});

test("the two new commands are wired", () => {
	// Asserted as quoted literals rather than bare substrings.
	//
	// A regex like /octavius_browser_act/ is satisfied by a comment or a doc
	// string, so it proves nothing about wiring. The bridge-wiring gate
	// (verify/bridge-wiring-gate.mjs, rule 6) requires the contract test to
	// reference the surface as a real literal in code for exactly this reason,
	// and `octavius_browser_act` had no such test - so the surface was wired
	// without provable backing until now.
	assert.ok(
		client.includes('"octavius_browser_perceive"'),
		"octavius_browser_perceive is not invoked as a command literal",
	);
	assert.ok(
		client.includes('"octavius_browser_act"'),
		"octavius_browser_act is not invoked as a command literal",
	);
});

test("act goes through the TYPED command, not the untyped passthrough", () => {
	// Same reasoning as the perceive case: a caller asking for an action result
	// should get the typed `BrowserCommandResult`, which carries the verification
	// evidence and the `trust` tag that the untyped path drops.
	const act = /act:[\s\S]{0,1600}?octavius_browser_act/.exec(client);
	assert.ok(act, "act does not call octavius_browser_act");
	assert.ok(
		!/act:[\s\S]{0,1600}?octavius_browser_command/.test(client),
		"act is going through the untyped passthrough",
	);
});

test("perceive goes through the TYPED command, not the untyped passthrough", () => {
	// The untyped `octavius_browser_command` still works and is kept for
	// `search.ts` / `research.ts` / `media_search.ts`. But a caller asking for a
	// model should get one Rust has already validated - including `trust`, which
	// the untyped path dropped (D5).
	const perceive = /perceive:[\s\S]{0,1200}?octavius_browser_perceive/.exec(client);
	assert.ok(perceive, "perceive does not call octavius_browser_perceive");
	assert.ok(
		!/perceive:[\s\S]{0,1200}?octavius_browser_command/.test(client),
		"perceive is going through the untyped passthrough",
	);
});

test("every action wrapper carries the ref tuple", () => {
	// The eleven ref-taking actions each send `ref` AND `pageStateId`. A wrapper
	// that omits either one produces a request the outer fence refuses, which is
	// correct behaviour but a confusing failure for whoever called it.
	for (const tag of [
		"input.click",
		"input.doubleClick",
		"input.hover",
		"input.select",
		"input.check",
		"input.radio",
		"input.slider",
		"input.setDate",
		"input.upload",
		"input.drag",
	]) {
		const wrapper = new RegExp(`type: "${tag}"[\\s\\S]{0,240}?pageStateId`).exec(client);
		assert.ok(wrapper, `${tag} does not send pageStateId`);
	}
});

test("keyboard and scroll are present and take no ref", () => {
	assert.match(client, /type: "input\.keyboard"/);
	assert.match(client, /type: "input\.scroll"/);
});

test("drag sends BOTH refs", () => {
	// A drag with one ref is a click, and the target is whatever is under the
	// pointer at release time.
	const drag = /type: "input\.drag"[\s\S]{0,300}?\}\)/.exec(client);
	assert.ok(drag, "the drag wrapper was not found");
	assert.match(drag[0], /ref: sourceRef/);
	assert.match(drag[0], /target_ref: targetRef/);
	assert.match(drag[0], /pageStateId/);
});

test("upload does not claim to pre-validate its own path", () => {
	// The outbound policy has exactly one implementation, in Rust. An editor that
	// also checked would be a second thing to get wrong, and the worker refuses
	// anything not marked pre-validated anyway.
	assert.match(client, /type: "input\.upload"/);
	assert.ok(
		!/type: "input\.upload"[\s\S]{0,300}?preValidated:\s*true/.test(client),
		"the editor is minting its own pre-validation flag",
	);
});

test("the legacy elementId click is kept and marked deprecated", () => {
	// Four callers still use it. Deleting it now breaks the build; silently
	// changing its signature would be worse, because a ref passed where an id is
	// expected fails at the far end with a confusing code.
	assert.match(client, /@deprecated Use `clickRef/);
	assert.match(client, /clickRef:/);
	// Whitespace-tolerant on purpose: `/^\tclick:/` breaks the moment Biome
	// reformats the signature, which says nothing about whether the deprecated
	// overload is still there. `\s*` after the paren too - Biome wraps the
	// parameters onto their own lines.
	assert.match(client, /click:\s*\(\s*elementId:\s*string/);
});

test("the research ledger is carried through the command result", () => {
	assert.match(client, /research\?: ResearchLedger/);
});
