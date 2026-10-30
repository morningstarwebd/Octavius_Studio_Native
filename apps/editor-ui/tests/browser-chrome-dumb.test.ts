/**
 * browser-chrome-dumb.test.ts
 *
 * Phase 10 — the browser chrome is a view/controller for NATIVE browser
 * state. The React layer may render tabs / address bar / back / forward /
 * reload / Take Control, but it must never implement browser *semantics*:
 * cookies, session, cache, networking, navigation engine, auth, download
 * engine, permissions, storage, lifecycle. This test proves the negative by
 * reading the browser-agent feature source.
 *
 * Phase 11 — the existing Agent X seam is the ONE gateway:
 *   Agent X → browserService → octavius_browser_command → agent_browser_request
 *           → request_embedded → BrowserHost
 * No parallel BrowserGateway/BrowserService abstraction may exist.
 *
 * RUN: node --import tsx --test tests/browser-chrome-dumb.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const RUST = "../desktop/src-tauri/src";
const PANEL = "src/features/browser-agent";

function read(p: string): string {
	return readFileSync(p, "utf8");
}

/** Every source file under a directory (recursive), matching `ext`. */
function walk(dir: string, ext = /\.(ts|tsx)$/): string[] {
	const out: string[] = [];
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) out.push(...walk(full, ext));
		else if (ext.test(entry)) out.push(full);
	}
	return out;
}

/** Recursive concatenation of a Rust module tree (roots are thin). */
function readTree(dir: string): string {
	return readdirSync(dir, { recursive: true, encoding: "utf8" })
		.filter((file) => file.endsWith(".rs"))
		.sort()
		.map((file) => readFileSync(join(dir, file), "utf8"))
		.join("\n");
}

const panelFiles = walk(PANEL);
const lib = [
	read(join(RUST, "lib.rs")),
	read(join(RUST, "app.rs")),
	readTree(join(RUST, "commands")),
].join("\n");
const runtime = [
	read(join(RUST, "browser/runtime.rs")),
	readTree(join(RUST, "browser/runtime")),
].join("\n");

// ── Phase 10: the chrome is dumb ─────────────────────────────────────────

test("PHASE 10: the React chrome implements no browser semantics", () => {
	// These are the semantics WebView2 owns. If any appears as CODE in the
	// panel, React has started re-implementing a browser. Comments are
	// stripped first so prose about "no cookie copying" does not trip it.
	const forbidden: Array<[RegExp, string]> = [
		[/document\.cookie/, "cookie access"],
		[/\blocalStorage\b/, "browser storage"],
		[/\bsessionStorage\b/, "browser storage"],
		[/\bindexedDB\b/, "browser storage"],
		[/\.pushState\(/, "navigation engine"],
		[/\.replaceState\(/, "navigation engine"],
		[/XMLHttpRequest/, "networking"],
		[/\bfetch\s*\(/, "networking"],
		[/navigator\.serviceWorker/, "service worker / storage"],
		[/location\.assign\(/, "navigation engine"],
		[/location\.reload\(/, "navigation engine"],
		[/history\.(back|forward|go)\(/, "navigation engine"],
		[/new Notification\(/, "permission prompt (host owns permissions)"],
	];
	const offenders: string[] = [];
	for (const file of panelFiles) {
		const code = read(file)
			.replace(/\/\*[\s\S]*?\*\//g, "") // block comments
			.replace(/(^|\s)\/\/.*$/gm, "$1"); // line comments
		for (const [re, label] of forbidden) {
			if (re.test(code)) offenders.push(`${file}: ${label} (${re})`);
		}
	}
	assert.deepEqual(
		offenders,
		[],
		`the chrome grew browser semantics:\n${offenders.join("\n")}`,
	);
});

test("PHASE 10: the panel reaches the browser only through the native bridge", () => {
	// UI → browserService → native BrowserHost → WebView2. No custom browser
	// logic, no fake browser state, no direct network. `invokeNative` /
	// `invoke` (Tauri IPC) are the ONLY ways out.
	const client = read(join(PANEL, "browser-agent-client.ts"));
	assert.match(
		client,
		/invokeNative|invoke\s*[:=(]/,
		"the client must drive the native bridge",
	);
	const code = client
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/(^|\s)\/\/.*$/gm, "$1");
	assert.doesNotMatch(
		code,
		/\bfetch\s*\(|XMLHttpRequest/,
		"the client must not talk to the network directly",
	);
});

test("PHASE 10: the shell is a view for native state, not a state machine", () => {
	// Readiness / ownership / tabs all arrive from the host event stream
	// (`octavius://browser-event`) — the panel renders them, never computes
	// browser truth locally.
	const window = read(join(PANEL, "browser-agent-window.tsx"));
	assert.match(
		window,
		/host\.readiness|readinessLabel|waitingForUser/,
		"the panel must render host-provided state",
	);
});

// ── Phase 11: the one seam, no parallel gateway ──────────────────────────

test("PHASE 11: the Agent X seam is agent_browser_request, and only one", () => {
	assert.match(
		lib,
		/fn agent_browser_request\(/,
		"the embedded-only funnel is the seam",
	);
	// No second gateway type anywhere in the app source (the plan explicitly
	// rejects BrowserGateway / BrowserSession for architectural purity).
	for (const [dir, ext] of [
		["../desktop/src-tauri/src", /\.(rs)$/],
		["src", /\.(ts|tsx)$/],
	] as const) {
		for (const file of walk(dir, ext)) {
			const code = read(file);
			assert.doesNotMatch(
				code,
				/\b(BrowserGateway|class BrowserService|new BrowserSession)\b/,
				`${file} introduced a parallel gateway abstraction`,
			);
		}
	}
});

test("PHASE 11: every browser command funnels through request_embedded → host", () => {
	// The seam chain must be intact: no direct manager `.request(` (worker)
	// reachable from an Agent X entry, and the embedded transport is the one
	// that reaches BrowserHost.
	assert.match(runtime, /fn request_embedded\(/);
	assert.doesNotMatch(
		lib.replace(/mod tests \{[\s\S]*$/, ""),
		/\.lock\(\)\.request\(/,
		"an Agent X path can reach the legacy worker directly",
	);
});
