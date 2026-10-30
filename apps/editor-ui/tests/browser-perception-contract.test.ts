// Source-level invariants that must never regress (§10.3, C43).
//
// These are not "does the code work" tests - the behavioural suites cover that.
// These assert that certain *kinds* of code cannot come back, which is the only
// way to keep a decision made in Phase 0 from being quietly undone in Phase 9.
//
// ## Phase 22: the assertions moved onto the embedded path
//
// These used to scan `services/browser-agent-runtime/src` - the zero-dependency
// Node worker that drove an external Chromium over CDP. That worker, the second
// browser it launched, and the 397 MB staged runtime are all retired. Every
// property the worker used to hold is now a property of the Rust embedded path
// (`browser/embedded.rs` + `browser/perception/**`), so the same invariants are
// asserted against that source. The worker path is kept below only so the first
// test can prove the tree is actually gone rather than merely unreferenced.
//
// ## Why every scan strips comments first
//
// Four of the assertions below would fail on their own explanatory comments if
// they did not. `dom.mjs` said "There is no `setAttribute` in this file, and the
// test asserts it"; the actuation module documents the `Runtime.evaluate`
// actuation it replaced; the ref module explained a withdrawn term by naming it.
// Each of those is the module correctly documenting its own guarantee, and each
// would have failed a naive scan. A guard that cannot survive being explained is
// a guard that gets deleted rather than fixed.
//
// ## Why the scoping is narrow where it is narrow
//
// `base64` appears in `search.rs` - decoding Bing's `/ck/a?...&u=a1<base64url>`
// click wrappers - and in `research_candidates.rs`, decoding data-URL media
// metadata. That is URL handling, not perception, and the invariant is about
// *screenshots reaching the model as image data*. Asserting a blanket "no base64
// in the browser tree" would force a future contributor to either leave a real
// decoding bug in or work around a rule that does not apply to them. Each
// exception below is scoped and justified rather than globally forbidden.

import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { sep } from "node:path";
import { join } from "node:path";
import { test } from "node:test";

// Tests run with cwd = apps/editor-ui, so the repo root is two levels up.
const REPO = "../..";
const RUST_SRC = join(REPO, "apps/desktop/src-tauri/src");
const BROWSER_SRC = join(RUST_SRC, "browser");
const PERCEPTION_SRC = join(BROWSER_SRC, "perception");
const PERCEPTION_CDP = join(PERCEPTION_SRC, "cdp");
/** Retired in Phase 22. Kept only so this file can assert its absence. */
const WORKER_SRC = join(REPO, "services/browser-agent-runtime/src");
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

// ── Phase 22: the second browser is gone ─────────────────────────────────

test("the retired Node worker tree is gone, and nothing spawns a second browser", () => {
	// The worker was the last thing that could launch an external Chromium. It
	// is deleted, not merely unreachable: an unreachable copy still gets built,
	// still gets a config key, and still shows up in a stack trace.
	assert.equal(
		existsSync(WORKER_SRC),
		false,
		"services/browser-agent-runtime/src still exists; the worker must be deleted, not merely unreferenced",
	);
	assert.equal(
		existsSync(join(REPO, "services/browser-agent-runtime")),
		false,
		"the worker package still exists",
	);
	// And nothing in Rust may name it or the node.exe it ran under again.
	for (const file of rustFiles(RUST_SRC)) {
		const body = code(readFileSync(file, "utf8"));
		assert.ok(
			!body.includes("browser-agent-runtime") && !/\bnode\.exe\b/.test(body),
			`${relative(file)} references the retired Node worker`,
		);
	}
});

// ── §46, §160: perception reads the page, it does not go and get things ──

test("the perception path reaches no network and calls no model", () => {
	// If perception could fetch, the agent's "what the page says" would be able
	// to include something the page never said, and every honesty claim in the
	// system would rest on a convention rather than on the code.
	const files = rustFiles(PERCEPTION_SRC);
	assert.ok(files.length > 5, "expected the perception modules to be found");
	for (const file of files) {
		const body = code(readFileSync(file, "utf8"));
		for (const forbidden of [
			"reqwest",
			"hyper::",
			"TcpStream",
			"TcpListener",
			"UdpSocket",
			"std::net",
			"openai",
			"anthropic",
			"generate_text",
		]) {
			assert.ok(
				!body.includes(forbidden),
				`${relative(file)} contains ${forbidden}; perception must be a pure reader`,
			);
		}
	}
});

test("the research modules are offline too, not just perception/", () => {
	// §9.6: the research loop is deterministic, which is only meaningful if it
	// cannot call anything that would make it vary. Acquired bytes come through
	// the browser download path (Phase 16), never a direct HTTP client here.
	for (const file of rustFiles(BROWSER_SRC).filter((file) =>
		/[\\/]research_[^\\/]*\.rs$/.test(file),
	)) {
		const body = code(readFileSync(file, "utf8"));
		for (const forbidden of [
			"reqwest",
			"hyper::",
			"TcpStream",
			"TcpListener",
			"UdpSocket",
			"std::net",
		]) {
			assert.ok(
				!body.includes(forbidden),
				`${relative(file)} contains ${forbidden}; the research loop must be offline`,
			);
		}
	}
});

// ── rule 9: input goes through CDP, not through the DOM ──

test("input actuation goes through real CDP, never a synthetic in-page click", () => {
	// The worker's `n.click()` bypassed hit-testing, overlays and z-order, so a
	// click landed on whatever the DOM said was there rather than on what the
	// user would have hit. The embedded path dispatches real input events; this
	// is what keeps the synthetic path gone.
	const act = code(readFileSync(join(BROWSER_SRC, "act.rs"), "utf8"));
	assert.ok(
		act.includes("Input.dispatchMouseEvent"),
		"act.rs must dispatch real mouse input",
	);
	assert.ok(
		act.includes("Input.dispatchKeyEvent"),
		"act.rs must dispatch real key input",
	);
	for (const file of rustFiles(BROWSER_SRC)) {
		const body = code(readFileSync(file, "utf8"));
		assert.ok(
			!body.includes(".click("),
			`${relative(file)} calls .click(); actuation must go through real CDP input`,
		);
	}
});

test("the perception path never mutates the page it is observing", () => {
	// D3. The old `observe.mjs` wrote `data-octavius-ref` onto ~160 live nodes per
	// call, so perception changed the thing it was measuring. The Rust path reads
	// the AX tree and a DOM snapshot and writes nothing back.
	for (const file of rustFiles(PERCEPTION_SRC)) {
		assert.ok(
			!code(readFileSync(file, "utf8")).includes("setAttribute"),
			`${relative(file)} calls setAttribute; perception must not write to the page`,
		);
	}
});

// ── the things that must be *present* ──

test("the AX tree is actually read", () => {
	// The single biggest finding of the original assessment: `Accessibility.enable`
	// was called and the result thrown away. The AX tree is rung 1 of the
	// perception ladder; if this call goes, the whole ladder is decorative.
	const collect = code(readFileSync(join(BROWSER_SRC, "collect.rs"), "utf8"));
	assert.ok(
		collect.includes("Accessibility.getFullAXTree"),
		"collect.rs no longer reads the accessibility tree",
	);
	const ax = code(readFileSync(join(PERCEPTION_CDP, "ax_extract.rs"), "utf8"));
	assert.ok(
		ax.includes("fn parse_ax_tree"),
		"perception/cdp/ax_extract.rs no longer parses the AX tree",
	);
});

test("each tab is really attached, and there is more than one", () => {
	// The other big one: `Target.attachToTarget` was never called, so every tab
	// after the first read page 1. Multi-tab was fiction.
	//
	// The embedded path attaches a distinct WebView2 controller per tab and every
	// CDP call is scoped to that controller, so a second tab cannot read the
	// first. A single controller would reintroduce exactly the bug.
	const host = code(
		rustFiles(join(BROWSER_SRC, "host"))
			.map((file) => readFileSync(file, "utf8"))
			.join("\n"),
	);
	assert.ok(
		host.includes("ui.controllers.insert"),
		"a controller must be registered per tab, or tab 2 reads tab 1",
	);
	const collect = code(readFileSync(join(BROWSER_SRC, "collect.rs"), "utf8"));
	assert.ok(
		collect.includes("request.tab.as_deref()"),
		"each collection must resolve its own tab, or every tab reads the active one",
	);
});

// ── §14: no screenshots anywhere in the browser path ──

test("nothing captures a screenshot", () => {
	// The promise is structural perception, not vision. A screenshot would be a
	// second source of truth: the user comparing the panel against the browser
	// would be comparing two different things.
	for (const file of rustFiles(RUST_SRC)) {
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
	// Scoped to perception rather than the whole Rust tree: `search.rs`
	// legitimately base64-decodes Bing click wrappers (`/ck/a?...&u=a1<base64url>`)
	// and `research_candidates.rs` decodes data-URL media metadata. Both are
	// URL/metadata handling and have nothing to do with showing the model a
	// picture. The invariant is "no image data reaches the model", and a blanket
	// ban would only teach people to work around it.
	for (const file of rustFiles(PERCEPTION_SRC)) {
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
	const roots = [RUST_SRC, join(REPO, "apps/editor-ui/src")];
	const hits: string[] = [];
	for (const root of roots) {
		let candidates: string[];
		try {
			candidates = [
				...filesUnder(root, ".mjs"),
				...filesUnder(root, ".rs"),
				...filesUnder(root, ".ts"),
				...filesUnder(root, ".tsx"),
				...filesUnder(root, ".json"),
			];
		} catch {
			continue; // a root that does not exist guards nothing.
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
	// §0.D.2. The whole perception stack is hand-written against the embedded
	// browser engine's CDP. A `browser-use` / headless-chrome dependency would
	// reintroduce exactly the screenshot-driven model the design rejects, and
	// would do it invisibly - as a second browser the host does not own.
	const manifest = readFileSync(
		join(REPO, "apps/desktop/src-tauri/Cargo.toml"),
		"utf8",
	);
	for (const crate of [
		"headless_chrome",
		"fantoccini",
		"thirtyfour",
		"chromiumoxide",
		"webdriver",
		"playwright",
		"selenium",
	]) {
		assert.ok(
			!new RegExp(`^\\s*${crate}\\b`, "m").test(manifest),
			`Cargo.toml declares a browser-automation crate: ${crate}`,
		);
	}
	// A *module reference*, which is what a dependency actually looks like in
	// source. The adapter class used to carry the old library's name; that was
	// history rather than dependency but read as a dependency to anyone who did
	// not already know, so it is now named for what it is.
	for (const file of rustFiles(BROWSER_SRC)) {
		const body = code(readFileSync(file, "utf8"));
		assert.ok(
			!/(?:extern crate|use)\s+[\w:]*browser[-_]?use/i.test(body),
			`${relative(file)} imports a browser-automation module; the embedded stack is hand-written for a reason`,
		);
	}
});

test("there is no second browser process, and one Octavius-owned profile", () => {
	// §0.D.3, restated for the packaged-Chromium substrate. Two browsers means
	// the agent drives one and the user watches another, which is the failure the
	// entire single-session design exists to prevent.
	//
	// The profile IS ours: one Chromium process, launched once, with exactly one
	// `--user-data-dir` under Octavius's app data. That is what makes cookies,
	// logins and history persist across restarts without ever touching the
	// user's own Chrome or Edge profile.
	//
	// `src/bin/` holds DIAGNOSTIC reproducer binaries (e.g. chrome_launch_probe:
	// "diagnostic only, never production") that deliberately mirror the
	// production arg vector to compare spawn contexts. They are not launch
	// paths — the invariant below therefore scans production sources only.
	const rust = rustFiles(RUST_SRC)
		.filter((file) => !file.includes(`${sep}bin${sep}`))
		.map((file) => code(readFileSync(file, "utf8")));

	// `user-data-dir` is BUILT exactly once: one launch recipe, one
	// Octavius-owned profile. Two construction sites would be a second browser,
	// or two browsers fighting over one profile. (A trace line may quote the
	// flag when logging the already-built argument vector; that is not a second
	// construction site and is deliberately not counted here.)
	assert.equal(
		rust.filter((body) => /format!\("--user-data-dir=/.test(body)).length,
		1,
		"exactly one place may build --user-data-dir: the one browser launch",
	);
	// A user's installed browser is never the product's browser.
	for (const launcher of [
		/Command::new\s*\(\s*["'](?:chrome|msedge|chromium|brave)\.exe["']/i,
		/Command::new\s*\(\s*(?:chrome|msedge|chromium|brave)\b(?!\.exe)/i,
		/"C:\\\\Program Files[^"]*\\(?:Chrome|Edge)\\/i,
	]) {
		assert.equal(
			rust.filter((body) => launcher.test(body)).length,
			0,
			`the user's installed browser must never be launched: ${launcher}`,
		);
	}
	// Exactly one place launches a browser process at all.
	assert.equal(
		rust.filter((body) => /Command::new\s*\(&?\s*exe\b/.test(body)).length,
		1,
		"there is exactly one browser launch path",
	);
	assert.ok(
		rust.some((body) => body.includes("remote-debugging-port")),
		"the packaged browser must be launched with a CDP endpoint",
	);
	assert.equal(
		rust.filter((body) => /\bnode\.exe\b|browser-agent-runtime/.test(body))
			.length,
		0,
		"the Node worker is gone; nothing may resolve or spawn it",
	);
});

test("the browser substrate is Chromium over CDP, not CEF", () => {
	// The migration replaced the substrate, not the product: no CEF import
	// library, no C ABI, no CEF window, anywhere in the production Rust tree.
	const rust = rustFiles(RUST_SRC).map(
		(file) => [relative(file), code(readFileSync(file, "utf8"))] as const,
	);

	assert.ok(rust.length > 0, "no Rust sources were inspected");
	for (const [file, body] of rust) {
		assert.ok(
			!/octavius_cef_|libcef|CefBrowser|CefWindow/i.test(body),
			`${file} still reaches for CEF; the production browser is packaged Chromium`,
		);
	}
	assert.ok(
		rust.some(
			([, body]) => body.includes("set_parent") || body.includes("SetParent"),
		),
		"native hosts the real Chromium window instead of creating a CEF child window",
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
	const withdrawn = "content-addressed";
	const browserUi = join(REPO, "apps/editor-ui/src/features/browser-agent");
	for (const file of [
		...rustFiles(BROWSER_SRC),
		...filesUnder(browserUi, ".ts"),
		...filesUnder(browserUi, ".tsx"),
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
