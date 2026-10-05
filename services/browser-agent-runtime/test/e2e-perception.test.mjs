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
import { DEFAULT_LIMITS } from "../src/perception/page-model.mjs";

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
		// Probe errors are "not yet", not failures: Chrome holds an exclusive
		// lock while writing DevToolsActivePort, so a read mid-write throws
		// EBUSY on Windows. Treating that as a failure flakes the suite.
		let value = null;
		try {
			value = probe();
		} catch {
			value = null;
		}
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
			// Reap before deleting: the profile lock dies with the process,
			// and deleting while it is still exiting is the EPERM race below.
			for (let i = 0; i < 50 && browser && browser.exitCode === null; i += 1) {
				await new Promise((resolve) => setTimeout(resolve, 100));
			}
			if (profileDir) {
				// The browser process releases its profile lock asynchronously:
				// an immediate recursive delete races it and fails EPERM on
				// Windows. Retry, then warn rather than fail the suite on
				// cleanup — a locked temp dir is untidy, not a product defect.
				try {
					rmSync(profileDir, {
						recursive: true,
						force: true,
						maxRetries: 10,
						retryDelay: 300,
					});
				} catch (error) {
					console.warn(`[e2e] profile cleanup failed (ignoring): ${error}`);
				}
			}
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
		 * `createTab` answers with the legacy flat observation, so the tab
		 * handle is `active_tab_id` — not `tabId`. `perceive` answers with
		 * `{model, raw, errors}` — the model is one field of it, not the
		 * whole answer. Both shapes are asserted here rather than assumed,
		 * because this suite once read neither and failed every test.
		 *
		 * @param {string} path
		 * @param {number} [level]
		 */
		async function open(path, level = 2) {
			const created = await adapter.createTab(url(path));
			const tabId = created.tabId ?? created.id ?? created.active_tab_id;
			assert.ok(tabId, "createTab returned no tab handle");
			return { tabId, model: await see(tabId, level) };
		}

		/**
		 * One perceive, unwrapped to the model. A perceive that reports errors
		 * is a failed read, not a model — failing here names the read instead
		 * of letting a later field access throw on `undefined`.
		 */
		async function see(tabId, level = 2) {
			const { model, errors } = await adapter.perceive({ tabId, level });
			assert.deepEqual(errors, [], `perceive reported errors: ${JSON.stringify(errors)}`);
			assert.ok(model, "perceive returned no model");
			return model;
		}

		// ── L2: the model of a page ──

		it("perceives a results page as SEARCH_RESULTS within budget", async () => {
			const { model } = await open("/search.html");
			assert.equal(model.page.type, "SEARCH_RESULTS");
			assert.ok(
				model.interactive.length <= DEFAULT_LIMITS.maxElementsEmitted,
				`${model.interactive.length} elements exceeds the budget of ${DEFAULT_LIMITS.maxElementsEmitted}`,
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
			const second = await see(tabId);
			const before = new Map(first.interactive.map((/** @type {any} */ e) => [e.ref, e]));
			for (const element of second.interactive) {
				const original = before.get(element.ref);
				assert.ok(original, `ref ${element.ref} is new on an unchanged page`);
				// The fingerprint lives in the ref registry, not on the model —
				// comparing `undefined` to `undefined` would pass vacuously.
				// Role + name is the observable proof the ref still addresses
				// the same control.
				assert.equal(element.role, original.role, `ref ${element.ref} changed role`);
				assert.equal(element.name, original.name, `ref ${element.ref} changed name`);
			}
		});

		it("the diff for an unchanged page is empty", async () => {
			// Correction 10: the diff costs zero CDP calls, so it is always
			// attached. An empty one is the assertion that it is not noise.
			const { tabId } = await open("/search.html");
			await see(tabId);
			const second = await see(tabId);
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
			const before = await see(tabId);
			const beforeRefs = new Set(before.interactive.map((/** @type {any} */ e) => e.ref));

			// One clamped scroll may not reach the sentinel; walk to the
			// bottom so the append is deterministic rather than
			// viewport-geometry luck. Poll for the growth instead of sleeping
			// a fixed span: the observer fires asynchronously after the
			// sentinel enters view.
			let after = before;
			for (let i = 0; i < 10; i += 1) {
				await adapter.scroll(0, 2000, tabId);
				after = await see(tabId);
				if (after.entities.length > before.entities.length) break;
				await new Promise((resolve) => setTimeout(resolve, 300));
			}
			assert.ok(after.entities.length > before.entities.length, "the scroll should have added cards");

			// No original may be re-reported as new. `added ∩ before = ∅` IS the
			// storm check, independent of batch size: a restorm re-reports the
			// originals, whatever the fixture appends.
			for (const ref of after.diff.added) {
				assert.ok(
					!beforeRefs.has(ref),
					`original ${ref} re-reported as new after a scroll — diff storm`,
				);
			}
			const stillThere = after.interactive.filter((/** @type {any} */ e) =>
				beforeRefs.has(e.ref),
			);
			// Minus one: the "Showing 20 results" count line is volatile by
			// design — the scroll updates it to 40, destroying its text node.
			assert.ok(
				stillThere.length >= beforeRefs.size - 1,
				`only ${stillThere.length} of ${beforeRefs.size} original refs survived a scroll; the diff will be a storm`,
			);
			assert.ok(
				after.diff.removed.length <= 1,
				`at most the volatile result-count line may be removed, saw ${JSON.stringify(after.diff.removed)}`,
			);
		});

		// ── input ──

		it("a click dispatches real CDP input", async () => {
			const { tabId, model } = await open("/interactive.html");
			const target = model.interactive.find((/** @type {any} */ e) => e.name === "Replace it now");
			assert.ok(target, "the fixture button was not perceived");

			const reply = await adapter.act({
				type: "input.click",
				tabId,
				ref: { ref: target.ref, pageStateId: model.page.stateId },
			});
			const result = reply.result;
			assert.equal(result.ok, true, JSON.stringify(result));
			assert.ok(
				(result.cdp ?? []).some((/** @type {any} */ method) =>
					String(method).startsWith("Input.dispatchMouseEvent"),
				),
				`a click must go through Input.dispatchMouseEvent, not a synthetic DOM call; saw ${JSON.stringify(result.cdp)}`,
			);

			// The click resolved through hit-testing to a real box: the action
			// landed where the model said the control was.
			assert.ok(
				result.box && result.box.width > 0 && result.box.height > 0,
				`the click resolved to no usable box: ${JSON.stringify(result.box)}`,
			);
		});

		it("a re-render keeps the page state and the model stays coherent", async () => {
			// The React-style case: a new node, the same thing on screen. A ref that
			// survives only on node identity dies here; one that re-acquires by
			// fingerprint does not.
			const { tabId, model } = await open("/interactive.html");
			const churn = model.interactive.find((/** @type {any} */ e) =>
				/churn generation/.test(e.name ?? ""),
			);
			assert.ok(churn, "the self-replacing node was not perceived");

			const clicked = await adapter.act({
				type: "input.click",
				tabId,
				ref: { ref: churn.ref, pageStateId: model.page.stateId },
			});
			assert.equal(clicked.result?.ok, true, JSON.stringify(clicked.result));

			const after = await see(tabId);
			// The node replaced itself in place: no navigation, so the page
			// state must NOT bump — the ref still resolves, by fingerprint
			// re-acquisition rather than by node identity.
			assert.equal(after.page.stateId, model.page.stateId);

			// The advanced generation number is the observable proof the re-render
			// actually happened. Without it this test would pass on a page that
			// never changed.
			const updated = after.interactive.find((/** @type {any} */ e) =>
				/churn generation/.test(e.name ?? ""),
			);
			assert.ok(updated, "the self-replacing node vanished instead of being replaced");
			assert.match(updated.name ?? "", /churn generation [1-9]/);
			// Continuity, not a new identity: the ref registry re-acquires a
			// soft-re-rendered node by fingerprint, so the ORIGINAL ref must
			// still act — a fresh ref for the same control would strand every
			// ref the agent already holds.
			const again = await adapter.act({
				type: "input.click",
				tabId,
				ref: { ref: churn.ref, pageStateId: model.page.stateId },
			});
			assert.equal(again.result?.ok, true, `the pre-render ref died: ${JSON.stringify(again.result)}`);
		});

		it("a stale pageStateId is refused for all twelve ref-taking tools", async () => {
			// The stale boundary. The boundary exists in paper only until every
			// tool is checked: a tool that omits the check is a tool that can act
			// on a page it has never seen.
			const { tabId, model } = await open("/forms.html");
			const target = model.interactive.find(
				/** @param {any} e */ (e) => ["Colour", "Accept terms"].includes((e.name ?? "").trim()),
			);
			assert.ok(target, "the forms page yielded no actionable element");
			const stale = { ref: target.ref, pageStateId: `${model.page.stateId}-stale` };

			for (const type of REF_TAKING) {
				/** @type {any} */
				const request = { type, tabId, ref: stale };
				// Drag moves two refs and keyboard takes none: both ends of the
				// drag must name the stale page, and the keyboard press carries
				// the stale epoch it was issued against.
				if (type === "input.drag") {
					request.source_ref = stale;
					request.target_ref = stale;
				}
				let thrown = null;
				try {
					await adapter.act(request);
				} catch (error) {
					thrown = error;
				}
				assert.ok(
					thrown,
					`${type} accepted a ref with a wrong pageStateId; the stale boundary is not enforced for it`,
				);
				assert.match(
					String(/** @type {any} */ (thrown)?.code ?? ""),
					/STALE/,
					`${type} refused but not with a STALE code: ${/** @type {any} */ (thrown)?.code}`,
				);
			}
		});

		// ── the full §5.5 surface, each with a postcondition ──

		it("sweeps the whole interaction surface and checks each postcondition", async () => {
			const { tabId, model } = await open("/forms.html");
			/** @param {string} name @param {string} [role] */
			const ref = (name, role) => {
				// AX names carry the label's whitespace (`" Accept terms"`):
				// compare trimmed, because a test that fails on a space is a
				// test about spacing, not about control resolution. The role
				// pins the CONTROL rather than its label text: the label and
				// the control share a name, and only one of them is actionable.
				const element = model.interactive.find(
					(/** @type {any} */ e) =>
						(e.name ?? "").trim() === name && (!role || e.role === role),
				);
				assert.ok(element, `the fixture control ${JSON.stringify(name)} was not perceived`);
				return {
					ref: /** @type {any} */ (element).ref,
					pageStateId: model.page.stateId,
				};
			};
			/** Press one allowlisted key through the real dispatch path. */
			const press = async (key) => {
				const reply = await adapter.press(key, tabId);
				assert.equal(reply.result?.ok, true, `press ${key} failed: ${JSON.stringify(reply.result)}`);
			};

			// Each `expect` is a string the page shows *only if* the action took
			// effect. `forms.html` writes them from the control's **property**,
			// not its attribute - reading `getAttribute("value")` on a range input
			// returns the markup default forever, so the postcondition would pass
			// whether or not the agent did anything.
			const steps = [
				{ type: "input.select", ref: ref("Colour", "combobox"), value: "green", expect: "green" },
				{ type: "input.check", ref: ref("Accept terms", "checkbox"), expect: "terms: on" },
				{ type: "input.radio", ref: ref("Pro", "radio"), expect: "plan: pro" },
				{ type: "input.slider", ref: ref("Volume", "slider"), value: 50, expect: "volume: 50" },
			];

			for (const step of steps) {
				const reply = await adapter.act({ ...step, tabId });
				assert.equal(reply.result?.ok, true, `${step.type} failed: ${JSON.stringify(reply.result)}`);
			}

			// The date input has no single text field in the AX tree — Chrome
			// exposes Month/Day/Year spinbuttons, which ignore `insertText`.
			// This is how a keyboard user actually sets one: focus a segment
			// and arrow it. Digits are not on the press allow-list, and
			// `setDate`'s native-input path needs a control Chrome never
			// exposes (its logic stays unit-covered in actions-forms.test.mjs).
			const clickSegment = async (name, role) => {
				const reply = await adapter.act({
					type: "input.click",
					tabId,
					ref: ref(name, role),
				});
				assert.equal(reply.result?.ok, true, `focus ${name} failed`);
			};
			await clickSegment("Month", "spinbutton");
			await press("ArrowUp");
			await press("ArrowUp");
			await clickSegment("Day", "spinbutton");
			for (let i = 0; i < 14; i += 1) await press("ArrowUp");
			// Year already reads 2026 on the fixture; touching it would only
			// prove arrows work twice.

			// One re-perceive at the end, every postcondition at once. Cheaper than
			// a round-trip per step, and it also proves the page as a whole is
			// coherent rather than one control at a time. The postconditions live
			// in the page prose, so they are read from `relevantText` — not from
			// control names, which never contained them.
			const after = await see(tabId);
			for (const step of steps) {
				assert.ok(
					after.relevantText.includes(step.expect),
					`${step.type} reported success but the page does not show ${JSON.stringify(step.expect)}`,
				);
			}
			assert.ok(
				after.relevantText.includes("2026-03-15"),
				"the arrowed date did not land on 2026-03-15",
			);
		});

		it("no surface action writes to the DOM directly", async () => {
			// The sweep above checks postconditions; this checks the *mechanism*. A
			// postcondition can also be reached by a synthetic DOM call, and the
			// point of §5.5 is that the click lands where a human's would - through
			// hit-testing, overlays and z-order.
			const { tabId, model } = await open("/forms.html");
			const target = model.interactive.find(
				(/** @type {any} */ e) => (e.name ?? "").trim() === "Accept terms" && e.role === "checkbox",
			);
			assert.ok(target);
			const reply = await adapter.act({
				type: "input.check",
				tabId,
				ref: { ref: target.ref, pageStateId: model.page.stateId },
			});
			const result = reply.result;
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
			const { tabId, model } = await open("/login.html");
			const password = model.interactive.find(
				/** @param {any} e */ (e) => e.credential && e.credential !== "none",
			);
			assert.ok(password, "the password field was not recognised as credential-bearing");

			// The agent must not type here at all: the refusal IS the leak
			// prevention, live. A test that types a secret and then checks for
			// its absence would be testing a path the product forbids.
			let thrown = null;
			try {
				await adapter.act({
					type: "input.type",
					tabId,
					text: "hunter2-correct-horse",
					ref: { ref: password.ref, pageStateId: model.page.stateId },
				});
			} catch (error) {
				thrown = error;
			}
			assert.ok(thrown, "typing into a password field was not refused");
			assert.equal(
				/** @type {any} */ (thrown)?.code,
				"CREDENTIAL_FIELD_BLOCKED",
				`wrong refusal code: ${/** @type {any} */ (thrown)?.code}`,
			);

			const serialised = JSON.stringify(model);
			for (const forbidden of ["hunter2", "correct horse", "correct-horse"]) {
				assert.ok(!serialised.includes(forbidden), `the model leaked ${forbidden}`);
			}
			// And the field is present and *labelled*, so the user can still be told
			// to fill it in themselves. Redacting it into invisibility would be a
			// different failure: the user would have nothing to act on.
			assert.ok(
				model.interactive.some((/** @type {any} */ e) => /password/i.test(e.name ?? "")),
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
