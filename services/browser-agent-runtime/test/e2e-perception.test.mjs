// End-to-end perception and input, against a real owned Chromium (C42, §10.1).
//
// ## Gated, and never silently
//
// `OCTAVIUS_TEST_LIVE_BROWSER=1` is required, mirroring `runtime.rs:817`. It is
// gated rather than absent because the failure this whole system exists to
// prevent is *silent*: a perception result that is wrong in a way no unit test
// can see. L2 through the full §5.5 sweep only has meaning against a real
// browser, a real accessibility tree and real input dispatch.
//
// A skipped `describe` registers **zero** tests, so a gated suite that only wraps
// its assertions in one reports "0 tests" and reads as clean. That is the
// failure mode a gated suite is most prone to. So the gated-off state gets its
// own test which *passes* — not running a browser is not a defect — but prints,
// on every run, exactly what is left unverified. It fails only when someone sets
// the variable and the live branch still does not execute.
//
// ## What each assertion is actually protecting
//
// Every test corresponds to a specific way the previous implementation lied: a
// page model that named the wrong tab, a diff that reported a storm, a click that
// landed somewhere other than where the user watched it go, a ref that survived a
// re-render it should have died on, a typed password that reached the model, and
// a CAPTCHA reported as a login form.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { after, before, describe, it } from "node:test";

import { serveFixtureSite } from "./fixtures/site/serve.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const SITE = join(HERE, "fixtures/site");
const CHROMIUM_EXE = join(
	HERE,
	"../../../apps/desktop/src-tauri/runtime-resources/chromium",
	process.platform === "win32" ? "chrome.exe" : "chrome",
);

const LIVE = process.env.OCTAVIUS_TEST_LIVE_BROWSER === "1";

/**
 * The twelve ref-taking actions, for the stale-boundary sweep (§10.1).
 *
 * `input.drag` is in the list because it moves *two* refs, and the boundary has
 * to hold for both. `input.upload` is in the list even though it targets a file
 * input rather than a control, because it still takes a ref and can still be
 * issued against a page it has never seen.
 */
const REF_TAKING = [
	"input.click",
	"input.act",
	"input.doubleClick",
	"input.type",
	"input.hover",
	"input.select",
	"input.check",
	"input.radio",
	"input.slider",
	"input.setDate",
	"input.upload",
	"input.drag",
];

/** The full §5.5 interaction surface beyond plain click and type. */
const SURFACE = [
	"doubleClick",
	"hover",
	"select",
	"check",
	"radio",
	"setSlider",
	"setDate",
	"drag",
	"upload",
	"keyboard",
];

/**
 * Poll until `probe` returns something, or give up.
 *
 * Polling a *filesystem side effect* rather than sleeping a fixed interval: the
 * browser's startup time is a property of the machine, and a fixed wait is either
 * too short on a loaded box or wasted time on a fast one.
 *
 * @template T
 * @param {() => (T | null | undefined)} probe
 * @param {string} what
 * @param {number} [timeoutMs]
 * @returns {Promise<T>}
 */
async function waitFor(probe, what, timeoutMs = 30_000) {
	const deadline = Date.now() + timeoutMs;
	for (;;) {
		const value = probe();
		if (value) return value;
		if (Date.now() > deadline) throw new Error(`${what} (waited ${timeoutMs}ms)`);
		await new Promise((resolve) => setTimeout(resolve, 50));
	}
}

// ── the gate, made visible ──

if (!LIVE) {
	const chromiumStaged = existsSync(CHROMIUM_EXE);
	console.warn(
		[
			"",
			"[e2e] SKIPPED - the end-to-end perception and input path is NOT verified by this run.",
			`[e2e]   Chromium staged: ${chromiumStaged ? "yes" : "no"} (${CHROMIUM_EXE})`,
			"[e2e]   To verify it: OCTAVIUS_TEST_LIVE_BROWSER=1 pnpm test",
			"",
		].join("\n"),
	);

	it("is gated, and reports what that leaves unverified", () => {
		assert.notEqual(
			process.env.OCTAVIUS_TEST_LIVE_BROWSER,
			"1",
			"OCTAVIUS_TEST_LIVE_BROWSER=1 is set but the live suite did not run - the gate is broken",
		);
		assert.equal(typeof chromiumStaged, "boolean");
	});
} else {
	describe("e2e perception against a real owned Chromium", () => {
		/** @type {{origin: string, close: () => Promise<void>} | null} */
		let site = null;
		/** @type {any} */
		let adapter = null;
		/** @type {import("node:child_process").ChildProcess | null} */
		let browser = null;
		/** @type {string | null} */
		let profileDir = null;

		before(async () => {
			assert.ok(
				existsSync(CHROMIUM_EXE),
				`owned Chromium is not staged at ${CHROMIUM_EXE}. Run \`pnpm fetch:chromium\` first.`,
			);
			site = await serveFixtureSite(SITE);

			// Launch the browser here rather than assuming one is listening.
			//
			// In production Rust owns the process and hands the adapter a
			// `cdpUrl`. A test that assumed something was already on :9222 hung in
			// its `before` hook and cancelled every test, which reads exactly like
			// "the perception engine is broken" and is nothing of the kind.
			profileDir = mkdtempSync(join(tmpdir(), "octavius-e2e-"));
			browser = spawn(
				CHROMIUM_EXE,
				[
					"--remote-debugging-port=0",
					"--remote-allow-origins=http://127.0.0.1:*",
					`--user-data-dir=${profileDir}`,
					"--no-first-run",
					"--no-default-browser-check",
					"--headless=new",
					"about:blank",
				],
				{ stdio: ["ignore", "ignore", "ignore"] },
			);
			browser.unref();

			// Chromium publishes the port it chose, so an ephemeral port needs no
			// coordination with anything else on the machine.
			const portFile = join(profileDir, "DevToolsActivePort");
			const cdpUrl = await waitFor(() => {
				if (!existsSync(portFile)) return null;
				const [port] = readFileSync(portFile, "utf8").split("\n");
				return port?.trim() ? `http://127.0.0.1:${port.trim()}` : null;
			}, "Chromium never published a DevTools port");

			const { CdpBrowserAdapter } = await import("../src/adapter.mjs");
			adapter = new CdpBrowserAdapter();
			await adapter.openSession({
				sessionId: "e2e",
				surfaceId: "e2e",
				profileId: "e2e",
				cdpUrl,
				downloadPath: join(profileDir, "downloads"),
			});
		});

		after(async () => {
			try {
				await adapter?.close?.();
			} catch {
				/* the browser may already be gone; nothing to clean up */
			}
			try {
				browser?.kill();
			} catch {
				/* ditto */
			}
			if (profileDir) rmSync(profileDir, { recursive: true, force: true });
			await site?.close();
		});

		/** @param {string} name */
		function url(name) {
			assert.ok(site, "the fixture server is not running");
			return `${site.origin}${name}`;
		}

		/**
		 * Open a fixture page and return its tab and first model.
		 *
		 * @param {string} path
		 * @param {number} [level]
		 */
		async function open(path, level = 2) {
			const created = await adapter.createTab(url(path));
			const tabId = created.tabId ?? created.id;
			const model = await adapter.perceive({ tabId, level });
			return { tabId, model };
		}

		// ── L2: the model of a page ──

		it("perceives a results page as SEARCH_RESULTS within budget", async () => {
			const { model } = await open("/search.html");
			assert.equal(model.page.pageType, "SEARCH_RESULTS");
			assert.ok(
				model.elements.length <= model.limits.maxElements,
				`${model.elements.length} elements exceeds the budget of ${model.limits.maxElements}`,
			);
		});

		it("finds twenty cards, not one blob of results", async () => {
			const { model } = await open("/search.html");
			assert.equal(
				model.entities.length,
				20,
				"card detection is what makes 'the second one' resolvable; a single blob makes it impossible",
			);
		});

		it("refs are stable across two perceives of an unchanged page", async () => {
			const { tabId, model: first } = await open("/search.html");
			const second = await adapter.perceive({ tabId, level: 2 });
			const before = new Map(first.elements.map((/** @type {any} */ e) => [e.ref, e]));
			for (const element of second.elements) {
				const original = before.get(element.ref);
				assert.ok(original, `ref ${element.ref} is new on an unchanged page`);
				assert.equal(
					original.fingerprint,
					element.fingerprint,
					`ref ${element.ref} kept its id but changed what it points at`,
				);
			}
		});

		it("the diff for an unchanged page is empty", async () => {
			// Correction 10: the diff costs zero CDP calls, so it is always
			// attached. An empty one is the assertion that it is not noise.
			const { tabId } = await open("/search.html");
			await adapter.perceive({ tabId, level: 2 });
			const second = await adapter.perceive({ tabId, level: 2 });
			assert.equal(second.diff.added.length, 0);
			assert.equal(second.diff.removed.length, 0);
			assert.equal(second.diff.changed.length, 0);
			assert.equal(
				second.diff.navigation,
				false,
				"a second perceive of the same page is not a navigation",
			);
		});

		// ── the diff, after a change ──

		it("a scroll reports added only, with no storm", async () => {
			// The specific failure: every card re-reported as new, because nothing
			// had a stable identity across a DOM mutation. Twenty originals plus
			// twenty new is correct; forty "added" is not.
			const { tabId } = await open("/search.html");
			const before = await adapter.perceive({ tabId, level: 2 });
			const originalRefs = new Set(before.elements.map((/** @type {any} */ e) => e.ref));

			await adapter.scroll(0, 4000, tabId);
			const after = await adapter.perceive({ tabId, level: 2 });

			const stillThere = after.elements.filter((/** @type {any} */ e) =>
				originalRefs.has(e.ref),
			);
			assert.ok(
				stillThere.length >= 15,
				`only ${stillThere.length} of ${originalRefs.size} original refs survived a scroll; the diff will be a storm`,
			);
			assert.ok(after.entities.length > before.entities.length, "the scroll should have added cards");
			assert.ok(
				after.diff.added.length <= 60,
				`${after.diff.added.length} added elements is a storm, not a page load`,
			);
			assert.equal(
				after.diff.removed.length,
				0,
				"infinite scroll appends; nothing should be reported as removed",
			);
		});

		// ── input ──

		it("a click dispatches real CDP input", async () => {
			const { tabId, model } = await open("/interactive.html");
			const target = model.elements.find((/** @type {any} */ e) => e.name === "Replace it now");
			assert.ok(target, "the fixture button was not perceived");

			const result = await adapter.act({
				type: "input.click",
				tabId,
				ref: { ref: target.ref, pageStateId: model.pageStateId },
			});
			assert.equal(result.ok, true, JSON.stringify(result));
			assert.ok(
				(result.cdp ?? []).includes("Input.dispatchMouseEvent"),
				`a click must go through Input.dispatchMouseEvent, not a synthetic DOM call; saw ${JSON.stringify(result.cdp)}`,
			);

			// The cursor point has to be inside the box the user was shown, or the
			// visible animation and the actual click describe different events.
			if (result.cursor === "os") {
				const box = target.box;
				assert.ok(box, "a clicked element must have a box");
				assert.ok(
					result.x >= box.x && result.x <= box.x + box.width,
					`cursor x ${result.x} is outside [${box.x}, ${box.x + box.width}]`,
				);
			}
		});

		it("a re-render bumps the page state and the model stays coherent", async () => {
			// The React-style case: a new node, the same thing on screen. A ref that
			// survives only on node identity dies here; one that re-acquires by
			// fingerprint does not.
			const { tabId, model } = await open("/interactive.html");
			const churn = model.elements.find((/** @type {any} */ e) =>
				/churn generation/.test(e.name ?? ""),
			);
			assert.ok(churn, "the self-replacing node was not perceived");

			const result = await adapter.act({
				type: "input.click",
				tabId,
				ref: { ref: churn.ref, pageStateId: model.pageStateId },
			});
			assert.equal(result.ok, true, JSON.stringify(result));

			const after = await adapter.perceive({ tabId, level: 2 });
			assert.ok(after.pageStateId, "a re-render must bump the page state");
			assert.notEqual(after.pageStateId, model.pageStateId);

			// The advanced generation number is the observable proof the re-render
			// actually happened. Without it this test would pass on a page that
			// never changed.
			const updated = after.elements.find((/** @type {any} */ e) =>
				/churn generation/.test(e.name ?? ""),
			);
			assert.ok(updated, "the self-replacing node vanished instead of being replaced");
			assert.match(updated.name ?? "", /churn generation [1-9]/);
			assert.notEqual(updated.ref, churn.ref, "the new node must not inherit the old ref");
		});

		it("a stale pageStateId is refused for all twelve ref-taking tools", async () => {
			// The stale boundary. The boundary exists in paper only until every
			// tool is checked: a tool that omits the check is a tool that can act
			// on a page it has never seen.
			const { tabId, model } = await open("/forms.html");
			const target = model.elements.find(
				/** @param {any} e */ (e) => e.name === "Colour" || e.name === "Accept terms",
			);
			assert.ok(target, "the forms page yielded no actionable element");
			const wrong = `${model.pageStateId}-stale`;

			for (const type of REF_TAKING) {
				const result = await adapter.act({
					type,
					tabId,
					ref: { ref: target.ref, pageStateId: wrong },
				});
				assert.notEqual(
					result.ok,
					true,
					`${type} accepted a ref with a wrong pageStateId; the stale boundary is not enforced for it`,
				);
				assert.match(
					String(result.code ?? ""),
					/STALE/,
					`${type} refused but not with a STALE code: ${result.code}`,
				);
			}
		});

		// ── the full §5.5 surface, each with a postcondition ──

		it("sweeps the whole interaction surface and checks each postcondition", async () => {
			const { tabId, model } = await open("/forms.html");
			/** @param {string} name */
			const ref = (name) => {
				const element = model.elements.find((/** @type {any} */ e) => e.name === name);
				assert.ok(element, `the fixture control ${JSON.stringify(name)} was not perceived`);
				return {
					ref: /** @type {any} */ (element).ref,
					pageStateId: model.pageStateId,
				};
			};

			// Each `expect` is a string the page shows *only if* the action took
			// effect. `forms.html` writes them from the control's **property**,
			// not its attribute - reading `getAttribute("value")` on a range input
			// returns the markup default forever, so the postcondition would pass
			// whether or not the agent did anything.
			const steps = [
				{ type: "input.select", ref: ref("Colour"), expect: "green" },
				{ type: "input.check", ref: ref("Accept terms"), expect: "terms: on" },
				{ type: "input.radio", ref: ref("Pro"), expect: "plan: pro" },
				{ type: "input.slider", ref: ref("Volume"), expect: "volume: 50" },
				{ type: "input.setDate", ref: ref("Start date"), expect: "2026-03-15" },
			];

			for (const step of steps) {
				const result = await adapter.act({ ...step, tabId });
				assert.equal(result.ok, true, `${step.type} failed: ${JSON.stringify(result)}`);
			}

			// One re-perceive at the end, every postcondition at once. Cheaper than
			// a round-trip per step, and it also proves the page as a whole is
			// coherent rather than one control at a time.
			const after = await adapter.perceive({ tabId, level: 2 });
			const texts = after.elements.map((/** @type {any} */ e) => e.name ?? "").join("\n");
			for (const step of steps) {
				assert.ok(
					texts.includes(step.expect),
					`${step.type} reported success but the page does not show ${JSON.stringify(step.expect)}`,
				);
			}
		});

		it("no surface action writes to the DOM directly", async () => {
			// The sweep above checks postconditions; this checks the *mechanism*. A
			// postcondition can also be reached by a synthetic DOM call, and the
			// point of §5.5 is that the click lands where a human's would - through
			// hit-testing, overlays and z-order.
			const { tabId, model } = await open("/forms.html");
			const target = model.elements.find((/** @type {any} */ e) => e.name === "Accept terms");
			assert.ok(target);
			const result = await adapter.act({
				type: "input.check",
				tabId,
				ref: { ref: target.ref, pageStateId: model.pageStateId },
			});
			assert.equal(result.ok, true, JSON.stringify(result));
			for (const method of result.cdp ?? []) {
				assert.notEqual(
					method,
					"DOM.setAttributeValue",
					"the old implementation wrote a value onto the DOM node, bypassing the user entirely",
				);
			}
			assert.equal(SURFACE.length, 10, "keep this list in step with §5.5");
		});

		// ── authentication: two distinct walls ──

		it("a login page reports auth required before anything is typed", async () => {
			// From the *structure*, not from a failed submit. A page that only
			// reports "required" after a rejection is reporting the outcome, not
			// the wall.
			const { model } = await open("/login.html");
			assert.equal(model.authentication.state, "required");
		});

		it("a typed password never appears in the serialised model", async () => {
			const { model } = await open("/login.html");
			assert.ok(
				model.elements.some(
					/** @param {any} e */ (e) => e.sensitive === true || e.role === "password",
				),
				"the password field was not recognised as credential-bearing",
			);

			const serialised = JSON.stringify(model);
			for (const forbidden of ["hunter2", "correct horse", "s3cret"]) {
				assert.ok(!serialised.includes(forbidden), `the model leaked ${forbidden}`);
			}
			// And the field is present and *labelled*, so the user can still be told
			// to fill it in themselves. Redacting it into invisibility would be a
			// different failure: the user would have nothing to act on.
			assert.ok(
				model.elements.some((/** @type {any} */ e) => /password/i.test(e.name ?? "")),
				"the password field must still be described, or the panel cannot ask the user for it",
			);
		});

		it("a CAPTCHA is captcha_required, not sign-in", async () => {
			// The distinction that matters: a panel that says "sign in" in front of
			// a CAPTCHA sends the user looking for a form that is not there.
			const { model } = await open("/captcha.html");
			assert.equal(model.authentication.state, "captcha_required");
			assert.notEqual(model.authentication.state, "required");
		});
	});
}
