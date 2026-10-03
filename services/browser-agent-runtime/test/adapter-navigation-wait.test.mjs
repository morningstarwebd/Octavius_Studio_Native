// Regression tests for the navigation wait in `adapter.mjs`.
//
// The bug this kills: `waitReady` polled `document.readyState`, which is NOT a
// navigation signal. Immediately after `Page.reload` / `Page.navigate` the
// PREVIOUS document is still current, so readyState is already `"complete"`
// and the wait returned on its first poll. In the real search flow —
// `tab.create(url)` → `page.reload` → `page.links` — link extraction therefore
// read the old DOM and a live search-engine page came back as "0 results"
// (observed live: `page.links` fired 40 ms after `page.reload`).
//
// The fix stamps the current document with a token and waits for that token to
// disappear before trusting readyState.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { CdpBrowserAdapter } from "../src/adapter.mjs";

const ADAPTER_SRC = readFileSync(
	new URL("../src/adapter.mjs", import.meta.url),
	"utf8",
);

/**
 * A document that only becomes the NEW one after N polls, with readyState
 * "complete" throughout — exactly its state immediately after a real reload.
 *
 * Only `transport.send` is stubbed, so `#stampDocument` / `waitForNavigation`
 * run their real implementations.
 *
 * @param {number} pollsBeforeCommit
 */
function harness(pollsBeforeCommit) {
	const doc = {
		token: /** @type {string | null} */ (null),
		readyState: "complete",
		polls: 0,
		location: "about:blank",
	};
	/** @type {string[]} */
	const expressions = [];
	const transport = /** @type {any} */ ({
		connected: () => true,
		send: async (
			/** @type {string} */ method,
			/** @type {any} */ params,
		) => {
			if (method !== "Runtime.evaluate") return {};
			const expression = String(params?.expression ?? "");
			expressions.push(expression);
			// `===` must be tested BEFORE `=`: the comparison expression
			// contains "__octaviusNavToken =" as a prefix.
			if (expression.includes("__octaviusNavToken ===")) {
				doc.polls += 1;
				if (doc.polls > pollsBeforeCommit) {
					// Committed: a brand new document, which by definition does
					// not carry the old document's token.
					doc.token = null;
					doc.location = "https://engine.example/results";
				}
				return { result: { value: doc.token !== null } };
			}
			if (expression.includes("__octaviusNavToken =")) {
				doc.token =
					/__octaviusNavToken = "([^"]+)"/.exec(expression)?.[1] ?? null;
				return { result: { value: true } };
			}
			if (expression.includes("document.readyState")) {
				return { result: { value: doc.readyState } };
			}
			return { result: { value: doc.location } };
		},
	});
	const adapter = new CdpBrowserAdapter();
	adapter.transport = transport;
	// `#evaluate` resolves the tab through `#tab`, so the tab must exist.
	adapter.tabs.set("t1", {
		targetId: "T1",
		sessionId: "sess-A",
		pageState: 0,
		owner: "agent",
		prev: null,
		alive: true,
	});
	adapter.activeTabId = "t1";
	// `#tab` also asks the target manager whether the target is alive.
	adapter.targets = /** @type {any} */ ({ isAlive: () => true });
	return { adapter, doc, expressions };
}

test("NAV-WAIT: the wait does not trust a stale readyState", async () => {
	// readyState is "complete" on the very first poll, so a readyState-only
	// wait returns immediately and the caller reads the PREVIOUS document.
const { adapter, doc } = harness(6);
	const token = await adapter.stampDocument("t1");
	assert.ok(token, "stamping must return a token");
	assert.equal(doc.token, token, "the token must exist on the current document");

	const started = Date.now();
	await adapter.waitForNavigation("t1", token, 5000);
	const waited = Date.now() - started;
	assert.ok(
		waited >= 400,
		`returned after ${waited}ms — it trusted the stale readyState instead of waiting for the new document`,
	);
	assert.equal(doc.location, "https://engine.example/results");
});

test("NAV-WAIT: a navigation that never commits times out instead of lying", async () => {
const { adapter } = harness(100_000);
	const token = await adapter.stampDocument("t1");
	await assert.rejects(
		() => adapter.waitForNavigation("t1", token, 1200),
		/ACTION_TIMEOUT/,
		"an uncommitted navigation must not resolve",
	);
});

test("NAV-WAIT: all five entry points stamp then wait", () => {
	// `navigate`, `back`, `forward`, `reload` and `createTab` each need the same
	// pair: stamp the outgoing document, then wait for it to be replaced.
	const stamps = ADAPTER_SRC.match(/this\.stampDocument\(/g)?.length ?? 0;
	const waits = ADAPTER_SRC.match(/this\.waitForNavigation\(/g)?.length ?? 0;
	assert.equal(stamps, 5, "every navigation entry point must stamp the document");
	assert.equal(waits, 5, "every navigation entry point must wait for the new one");

	// The stale-readyState wait is gone entirely, not merely unused: any future
	// call site would reintroduce reading a pre-navigation DOM.
	assert.ok(
		!/waitReady/.test(ADAPTER_SRC),
		"the stale readyState wait must not come back",
	);
	assert.match(ADAPTER_SRC, /async waitForNavigation\(/);
	assert.match(ADAPTER_SRC, /async stampDocument\(/);
});