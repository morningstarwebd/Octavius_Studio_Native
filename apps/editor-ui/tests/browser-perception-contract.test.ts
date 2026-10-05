// Source-level invariants that must never regress (§10.3, C43).
//
// These are not "does the code work" tests - the behavioural suites cover that.
// These assert that certain *kinds* of code cannot come back, which is the only
// way to keep a decision made in Phase 0 from being quietly undone in Phase 9.
//
// ## Why every scan strips comments first
//
// Four of the assertions below would fail on their own explanatory comments if
// they did not. `dom.mjs` says "There is no `setAttribute` in this file, and the
// test asserts it"; `act.mjs` documents the `Runtime.evaluate` actuation it
// replaced; `refs.mjs` explained a withdrawn term by naming it. Each of those is
// the module correctly documenting its own guarantee, and each would have
// failed a naive scan. A guard that cannot survive being explained is a guard
// that gets deleted rather than fixed.
//
// ## Why the scoping is narrow where it is narrow
//
// `base64` appears in `search.rs` - decoding Bing's `/ck/a?...&u=a1<base64url>`
// click wrappers. That is URL handling, not perception, and the invariant is
// about *screenshots reaching the model as image data*. Asserting a blanket
// "no base64 in the browser tree" would force a future contributor to either
// leave a real decoding bug in or work around a rule that does not apply to
// them. Each exception below is scoped and justified rather than globally
// forbidden.

import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

// Tests run with cwd = apps/editor-ui, so the repo root is two levels up.
const REPO = "../..";
const WORKER_SRC = join(REPO, "services/browser-agent-runtime/src");
const RUST_SRC = join(REPO, "apps/desktop/src-tauri/src");
const EDITOR_TOOLS = join(REPO, "apps/editor-ui/src/features/editor/ai/tools");

/**
 * Every file under `dir` with the given extension.
 *
 * Explicitly annotated because it is recursive: without a return type,
 * TypeScript cannot infer it and reports `implicitly has return type 'any'`.
 *
 * @param dir
 * @param extension
 * @returns {string[]}
 */
function filesUnder(dir: string, extension: string): string[] {
	/** @type {string[]} */
	const out: string[] = [];
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) out.push(...filesUnder(full, extension));
		else if (full.endsWith(extension)) out.push(full);
	}
	return out;
}

/** @param {string} dir */
function moduleFiles(dir: string): string[] {
	return filesUnder(dir, ".mjs");
}

/** @param {string} dir */
function rustFiles(dir: string): string[] {
	return filesUnder(dir, ".rs");
}

/**
 * Source with comments removed, so a module documenting its own guarantee does
 * not fail the guarantee's own test.
 * @param {string} source
 */
function code(source: string): string {
	return source
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1");
}

/**
 * @param {string} file
 * @returns {string}
 */
function relative(file: string): string {
	return file.replace(/\\/g, "/").split("/apps/").pop() ?? file;
}

// ── §46, §160: perception reads the page, it does not go and get things ──

test("perception/ reaches no network and calls no model", () => {
	// If perception could fetch, the agent's "what the page says" would be able
	// to include something the page never said, and every honesty claim in the
	// system would rest on a convention rather than on the code.
	const files = moduleFiles(join(WORKER_SRC, "perception"));
	assert.ok(files.length > 5, "expected the perception modules to be found");
	for (const file of files) {
		const body = code(readFileSync(file, "utf8"));
		for (const forbidden of [
			"fetch(",
			"XMLHttpRequest",
			"WebSocket",
			"node:http",
			"node:https",
			"openai",
			"anthropic",
			"generateText",
		]) {
			assert.ok(
				!body.includes(forbidden),
				`${relative(file)} contains ${forbidden}; perception must be a pure reader`,
			);
		}
	}
});

test("session/ is offline too, not just perception/", () => {
	// §9.6: the research loop is deterministic, which is only meaningful if it
	// cannot call anything that would make it vary.
	for (const file of moduleFiles(join(WORKER_SRC, "session"))) {
		const body = code(readFileSync(file, "utf8"));
		for (const forbidden of [
			"fetch(",
			"XMLHttpRequest",
			"WebSocket",
			"node:http",
		]) {
			assert.ok(
				!body.includes(forbidden),
				`${relative(file)} contains ${forbidden}; the research loop must be offline`,
			);
		}
	}
});

// ── rule 9: input goes through CDP, not through the DOM ──

test("actions/ contains no DOM actuation and no Runtime.evaluate", () => {
	// `n.click()` in the worker bypassed hit-testing, overlays and z-order, so a
	// click landed on whatever the DOM said was there rather than on what the
	// user would have hit. It is gone; this is what keeps it gone.
	for (const file of moduleFiles(join(WORKER_SRC, "actions"))) {
		const body = code(readFileSync(file, "utf8"));
		for (const forbidden of [".click(", "Runtime.evaluate"]) {
			assert.ok(
				!body.includes(forbidden),
				`${relative(file)} contains ${forbidden}; actuation must go through real CDP input`,
			);
		}
	}
});

test("perception/ never mutates the page it is observing", () => {
	// D3. The old `observe.mjs` wrote `data-octavius-ref` onto ~160 live nodes per
	// call, so perception changed the thing it was measuring.
	//
	// `source.mjs` is the one legitimate `setAttribute`, and it is scoped out on
	// purpose: it walks a *clone* inside a `Runtime.evaluate` string, clearing
	// value-bearing attributes so a typed password cannot be serialised into the
	// model. The live page is never touched, which is what makes it a redaction
	// rather than a mutation. A blanket ban would push someone to reintroduce the
	// live-page write this replaced.
	const files = moduleFiles(join(WORKER_SRC, "perception")).filter(
		(file) => !file.endsWith("source.mjs"),
	);
	for (const file of files) {
		assert.ok(
			!code(readFileSync(file, "utf8")).includes("setAttribute"),
			`${relative(file)} calls setAttribute; perception must not write to the page`,
		);
	}
	assert.ok(
		code(
			readFileSync(join(WORKER_SRC, "perception/source.mjs"), "utf8"),
		).includes("setAttribute"),
		"source.mjs redacts a clone and is expected to write attributes - if this ever changes, the clone is no longer a clone and the exemption must be revisited",
	);
});

// ── the things that must be *present* ──

test("the AX tree is actually read", () => {
	// The single biggest finding of the original assessment: `Accessibility.enable`
	// was called and the result thrown away. The AX tree is rung 1 of the
	// perception ladder; if this call goes, the whole ladder is decorative.
	const ax = readFileSync(join(WORKER_SRC, "perception/ax.mjs"), "utf8");
	assert.ok(
		code(ax).includes("Accessibility.getFullAXTree"),
		"perception/ax.mjs no longer reads the accessibility tree",
	);
});

test("targets are really attached, and there is more than one", () => {
	// The other big one: `Target.attachToTarget` was never called, so every tab
	// after the first read page 1. Multi-tab was fiction.
	// The call must be real code. `targets.mjs` also *mentions* the method in a
	// comment, and a substring scan cannot tell the two apart - so the assertion
	// is that it is invoked, not merely named. This was the single largest
	// finding of the original assessment: the call was absent, so every tab after
	// the first silently read page 1 and multi-tab was fiction.
	const targets = readFileSync(join(WORKER_SRC, "cdp/targets.mjs"), "utf8");
	assert.ok(
		/\.send\(\s*["']Target\.attachToTarget["']/.test(targets),
		"targets.mjs must actually invoke Target.attachToTarget, not just mention it",
	);
	// And the transport must carry a per-target session, which is the thing
	// attachment buys. A transport that only ever talks to page 1 would pass the
	// assertion above.
	const transport = code(
		readFileSync(join(WORKER_SRC, "cdp/transport.mjs"), "utf8"),
	);
	assert.ok(
		/sessionId/.test(transport),
		"the transport must route by per-target session, or tab 2 reads tab 1",
	);
});

// ── §14: no screenshots anywhere in the browser path ──

test("nothing captures a screenshot", () => {
	// The promise is structural perception, not vision. A screenshot would be a
	// second source of truth: the user comparing the panel against the browser
	// would be comparing two different things.
	for (const file of [...moduleFiles(WORKER_SRC), ...rustFiles(RUST_SRC)]) {
		const body = code(readFileSync(file, "utf8"));
		for (const forbidden of ["Page.captureScreenshot", "captureScreenshot"]) {
			assert.ok(
				!body.includes(forbidden),
				`${relative(file)} contains ${forbidden}; §14 forbids screenshots in the browser path`,
			);
		}
	}
});

test("the perception path never carries image bytes", () => {
	// Scoped to perception and session rather than the whole Rust tree:
	// `search.rs` legitimately base64-decodes Bing click wrappers
	// (`/ck/a?...&u=a1<base64url>`), which is URL handling and has nothing to do
	// with showing the model a picture. The invariant is "no image data reaches
	// the model", and a blanket ban would only teach people to work around it.
	for (const file of [
		...moduleFiles(join(WORKER_SRC, "perception")),
		...moduleFiles(join(WORKER_SRC, "session")),
		...moduleFiles(join(WORKER_SRC, "actions")),
		...rustFiles(join(RUST_SRC, "browser/perception")),
	]) {
		const body = code(readFileSync(file, "utf8"));
		assert.ok(
			!body.includes("base64"),
			`${relative(file)} handles base64; image bytes must never reach the model`,
		);
	}
});

test("no panel renders a picture of the page", () => {
	const window = readFileSync(
		join(
			REPO,
			"apps/editor-ui/src/features/browser-agent/browser-agent-window.tsx",
		),
		"utf8",
	);
	// Stripped, for the same reason as everywhere else: the file's own header
	// states the rule.
	const body = code(window);
	for (const forbidden of ["<img", "<canvas", "toDataURL", "screenshot"]) {
		assert.ok(
			!body.toLowerCase().includes(forbidden.toLowerCase()),
			`the window renders ${forbidden}, which would be a second source of truth`,
		);
	}
});

// ── §0.D: the deleted subsystems stay deleted ──

test("no makra string survives anywhere in the repo", () => {
	// §0.D.4. A deleted subsystem that leaves one import behind is a deleted
	// subsystem that still gets built, still gets a config key, and still shows up
	// in a stack trace. Checked across every source tree, not just the ones that
	// used it.
	const roots = [
		WORKER_SRC,
		RUST_SRC,
		join(REPO, "apps/editor-ui/src"),
		join(REPO, "apps/desktop/src-tauri/runtime-resources"),
	];
	/** @type {string[]} */
	const hits = [];
	for (const root of roots) {
		let candidates;
		try {
			candidates = [
				...filesUnder(root, ".mjs"),
				...filesUnder(root, ".rs"),
				...filesUnder(root, ".ts"),
				...filesUnder(root, ".tsx"),
				...filesUnder(root, ".json"),
			];
		} catch {
			continue; // runtime-resources may not exist yet; nothing to guard.
		}
		for (const file of candidates) {
			if (/makra/i.test(readFileSync(file, "utf8"))) hits.push(relative(file));
		}
	}
	assert.deepEqual(
		hits,
		[],
		`makra references survived in: ${hits.join(", ")}`,
	);
});

test("there is no external browser-automation dependency", () => {
	// §0.D.2. The whole perception stack is hand-written against CDP. A
	// `browser-use` dependency would reintroduce exactly the screenshot-driven
	// model the design rejects, and would do it invisibly.
	const pkg = JSON.parse(
		readFileSync(
			join(REPO, "services/browser-agent-runtime/package.json"),
			"utf8",
		),
	);
	assert.deepEqual(
		Object.keys(pkg.dependencies ?? {}),
		[],
		`the worker gained runtime dependencies: ${Object.keys(pkg.dependencies ?? {}).join(", ")}`,
	);
	// A *module reference*, which is what a dependency actually looks like in
	// source. The adapter class used to carry the old library's name; that was
	// history rather than dependency but read as a dependency to anyone who did
	// not already know, so it is now named for what it is.
	for (const file of moduleFiles(WORKER_SRC)) {
		const body = code(readFileSync(file, "utf8"));
		assert.ok(
			!/(?:import|require)\s*\(?\s*["'][^"']*browser[-_]?use/i.test(body),
			`${relative(file)} imports a browser-automation module; the CDP stack is hand-written for a reason`,
		);
	}
});

test("there is exactly one Chromium and exactly one profile", () => {
	// §0.D.3. Two browsers means the agent drives one and the user watches
	// another, which is the failure the entire single-session design exists to
	// prevent. One `--user-data-dir` for the same reason: a second profile is a
	// second set of cookies, so "the session the agent sees" stops being the
	// user's session.
	const rust = rustFiles(RUST_SRC).map((file) =>
		code(readFileSync(file, "utf8")),
	);
	const userDataDirs = rust.filter((body) => body.includes("user-data-dir"));
	assert.equal(
		userDataDirs.length,
		1,
		`found ${userDataDirs.length} --user-data-dir sites; there must be exactly one profile`,
	);

	// The single launch path is `chromium::resolve`. Any second `Command::new`
	// pointing at a browser binary is a second browser.
	const launchers = rust.filter((body) =>
		/Command::new\s*\(\s*(?:chrome|msedge|chromium|brave)/i.test(body),
	);
	assert.equal(
		launchers.length,
		0,
		"a second Chromium launch path appeared; route every launch through chromium::resolve",
	);
	assert.ok(
		rust.some((body) => body.includes("fn resolve")),
		"chromium::resolve is the single resolution point and must still exist",
	);
});

// ── the naming lock ──

test("the withdrawn ref term appears in no browser or perception comment", () => {
	// §0.C. The terminology is not cosmetic: the old name implied a ref is
	// derived from content and would survive a page-state change. It does not -
	// refs die wholesale on every bump. Calling them the old thing invites
	// reasoning about them the old way.
	//
	// Scoped to the browser tree and the perception path. The phrase is also
	// correct English in its ordinary sense - `lib.rs` describes
	// `project_ingest_source` as content-addressed, meaning deduped by content
	// hash, which is exactly what that function does. Banning the word repo-wide
	// would force someone to misdescribe working code to satisfy a rule about
	// refs, and a rule that gets worked around stops being a rule.
	//
	// `refs.mjs` originally failed this by explaining the withdrawal *using the
	// term*. A comment saying a word is banned is the one place the word is
	// guaranteed to survive a grep, which is how a terminology lock quietly
	// stops holding.
	const withdrawn = "content-addressed";
	for (const file of [
		...moduleFiles(WORKER_SRC),
		...rustFiles(join(RUST_SRC, "browser")),
		...filesUnder(
			join(REPO, "apps/editor-ui/src/features/browser-agent"),
			".ts",
		),
		...filesUnder(
			join(REPO, "apps/editor-ui/src/features/browser-agent"),
			".tsx",
		),
	]) {
		assert.ok(
			!readFileSync(file, "utf8").includes(withdrawn),
			`${relative(file)} uses the withdrawn ref term ${JSON.stringify(withdrawn)}`,
		);
	}
});

// ── already asserted elsewhere, kept here so the list is in one place ──

test("there is no script-evaluation tool exposed to the agent", () => {
	// `browser_eval` and friends would hand the agent arbitrary JavaScript in the
	// page, which is both the actuation rule and the sandbox rule at once.
	for (const file of filesUnder(EDITOR_TOOLS, ".ts")) {
		const body = code(readFileSync(file, "utf8"));
		for (const forbidden of [
			"browser_eval",
			"browser_execute_script",
			"browser_run_code",
		]) {
			assert.ok(
				!body.includes(forbidden),
				`${relative(file)} declares ${forbidden}`,
			);
		}
	}
});

test("the browser tool surface is exactly 43 tools", () => {
	// A count, not a list, so adding a tool without updating the perception
	// contract fails here. Eleven of them require a ref and a `pageStateId`; the
	// stale-boundary tests in `browser-stale-recovery.test.ts` cover those.
	// 43 = 36 + the SEVEN research stages: `browser_research_start`
	// (coordinator: tab, engine home, visible search, results + ledger),
	// `browser_research_expand` (one lead per call, persistent tabs),
	// `browser_research_discover` (the next related query on the SAME search tab,
	// so the agent can close the discovery loop itself when a pool runs dry),
	// `browser_research_takeover` (wall -> human, task kept),
	// `browser_research_resume` (wall -> verified recovery, on evidence only),
	// `browser_research_acquire` (one ranked candidate -> validated,
	// hashed, deduplicated Media Library asset) and `browser_research_fulfill`
	// (declare how many assets fulfill an asset-requesting task).
	const source = readFileSync(join(EDITOR_TOOLS, "browser-tools.ts"), "utf8");
	const tools = [...source.matchAll(/^\t\t(browser_[a-z_]+): tool\(\{/gm)].map(
		(m) => m[1],
	);
	assert.equal(
		tools.length,
		43,
		`expected 43 browser tools, found ${tools.length}`,
	);
	assert.equal(
		new Set(tools).size,
		tools.length,
		"two tools share a name; the map is keyed by it",
	);
});
