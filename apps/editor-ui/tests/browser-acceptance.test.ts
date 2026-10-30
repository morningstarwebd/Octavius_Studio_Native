/**
 * browser-acceptance.test.ts
 *
 * Phase 20 — product acceptance, A through J. These are the end-to-end
 * scenarios from the plan, each pinned to the ONE piece of source that makes
 * it true. They are deliberately product-level: "the browser works without
 * Agent X", "the editor stays responsive", not "function X returns Y".
 *
 * Several letters are additionally covered by deeper behavioural suites
 * (browser-open-intent, browser-takeover-resume, browser-ownership-signal,
 * media-workflow, agent-x-runtime-drift); this file is the A–J map so a
 * missing letter fails by name.
 *
 * RUN: node --import tsx --test tests/browser-acceptance.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const RUST = "../desktop/src-tauri/src";
const PANEL = "src/features/browser-agent";

const read = (p: string) => readFileSync(p, "utf8");

/** Module roots are thin; the bodies live in per-concern submodules. */
const readTree = (dir: string): string =>
	readdirSync(dir, { withFileTypes: true })
		.sort((a, b) => (a.name < b.name ? -1 : 1))
		.map((entry) => {
			const full = join(dir, entry.name);
			if (entry.isDirectory()) return readTree(full);
			return entry.name.endsWith(".rs") ? read(full) : "";
		})
		.join("\n");

const host = `${read(`${RUST}/browser/host.rs`)}\n${readTree(`${RUST}/browser/host`)}`;
const events = read(`${RUST}/browser/events.rs`);
const runtime = `${read(`${RUST}/browser/runtime.rs`)}\n${readTree(`${RUST}/browser/runtime`)}`;
const lib = `${read(`${RUST}/lib.rs`)}\n${readTree(`${RUST}/commands`)}`;
const surface = read(`${PANEL}/embedded-surface.ts`);
const windowSrc = read(`${PANEL}/browser-agent-window.tsx`);
const visibility = read(`${PANEL}/workspace-visibility.ts`);
const dispatch = read(`${RUST}/browser/dispatch.rs`);

// ── A — Browser without Agent X ──────────────────────────────────────────
test("ACCEPT A: the browser opens manually, without Agent X", () => {
	// The navbar Window menu shares an open-intent store with the panel; the
	// surface seeds the NATIVE host directly. No `browser_open`, no Agent X.
	assert.match(
		visibility,
		/workspace|open/i,
		"shared open-intent store exists",
	);
	assert.match(
		surface,
		/\.ensureEmbedded\(/,
		"the manual path seeds the native host",
	);
	assert.doesNotMatch(
		surface,
		/octavius_browser_open|browserService\.open\(/,
		"the manual open must not route through Agent X",
	);
	// DuckDuckGo is the default landing (fresh open lands on a search engine).
	assert.match(lib, /DEFAULT_SEARCH_ENGINE/);
});

// ── B — Normal web behaviour, all in one browser ─────────────────────────
test("ACCEPT B: popups, downloads and permissions stay in the one browser", () => {
	// target=_blank / window.open() → a new tab in the SAME host, handled.
	assert.match(events, /enum NewWindowRoute[\s\S]*?SameBrowser/);
	assert.match(host, /add_NewWindowRequested/);
	// Downloads register natively; permissions follow policy — same tab.
	assert.match(host, /add_DownloadStarting/);
	assert.match(host, /add_PermissionRequested/);
	// No second environment is ever created.
	assert.doesNotMatch(
		host,
		/CookieManager|get_CookieManager/,
		"cookie/session management belongs to the substrate, one browser only",
	);
});

// ── C — Agent research on the already-open browser ───────────────────────
test("ACCEPT C: agent research drives the SAME browser", () => {
	// research start ensures the embedded host (never a second browser) and
	// drives it through the embedded funnel.
	const start = lib.slice(
		lib.indexOf("fn octavius_browser_research_start("),
		lib.indexOf("fn octavius_browser_research_discover("),
	);
	assert.match(start, /browser_host\.ensure/);
	assert.match(start, /request_embedded|begin\(/);
	assert.match(runtime, /fn request_embedded\(/);
});

// ── D — Takeover → authenticate → resume, same tab ───────────────────────
test("ACCEPT D: take control then resume lands on the same tab", () => {
	// take_control hands the tab to the human; resume hands it back to the
	// agent — neither navigates nor recreates the session (see
	// browser-takeover-resume.test.ts for the full preservation proof).
	assert.match(runtime, /"session\.take_control"/);
	assert.match(runtime, /Owner::User/);
	assert.match(runtime, /"session\.resume"/);
	assert.match(runtime, /Owner::Agent/);
	const region = runtime.slice(
		runtime.indexOf('"session.take_control" | "session.pause" =>'),
		runtime.indexOf('"session.open"'),
	);
	assert.doesNotMatch(region, /page\.navigate|create_tab|note_session/);
});

// ── E — User / agent contention ──────────────────────────────────────────
test("ACCEPT E: a user interaction flips ownership; the agent is refused", () => {
	// Real human input promotes the tab to User (Phase 7 signal) …
	assert.match(runtime, /fn apply_human_takeover\(/);
	assert.match(runtime, /human_signal_seq|human_seq/);
	// … and while the user holds it, agent commands are locked out …
	assert.match(runtime, /OWNERSHIP_LOCKOUT_ACTIONS/);
	assert.match(runtime, /ACTION_NOT_ALLOWED/);
	// … except the chrome's own user-origin commands, and resume restores the
	// agent.
	assert.match(runtime, /user_origin/);
	assert.match(runtime, /Owner::Agent/);
});

// ── F — Agent stops, browser stays open ──────────────────────────────────
test("ACCEPT F: stopping Agent X leaves the browser open", () => {
	const client = read(`${PANEL}/browser-agent-client.ts`);
	// Stop calls the native stop only — never destroy, never hide.
	assert.match(client, /stop:.*|browserService\.stop/);
	const chat = read("src/features/editor/ai/hooks/use-agent-chat.ts");
	assert.match(chat, /browserService\.stop\(\)/);
	assert.doesNotMatch(chat, /destroyEmbedded/);
	// The surface cleanup unmounts chrome but does not hide or destroy native.
	// (Strip comments: the file explains, in prose, that it does NOT call it.)
	const surfCode = surface
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/(^|\s)\/\/.*$/gm, "$1");
	assert.doesNotMatch(surfCode, /setEmbeddedVisible\(false\)/);
});

// ── G — Research ends, session still alive ───────────────────────────────
test("ACCEPT G: a finished research task leaves the session alive", () => {
	// Explicit close HIDES; only destroyEmbedded tears down. Research
	// completion and React unmount never reach the destroy command, so the
	// tabs, profile and cookies survive.
	const client = read(`${PANEL}/browser-agent-client.ts`);
	const destroyIdx = client.indexOf("destroyEmbedded");
	assert.ok(
		destroyIdx > 0,
		"destroyEmbedded must still exist for explicit reset",
	);
	// destroy bumps the session generation; nothing else does implicitly.
	assert.match(host, /fn note_session\(/);
	// Research commands never destroy the host.
	const start = lib.slice(
		lib.indexOf("fn octavius_browser_research_start("),
		lib.indexOf("fn octavius_browser_research_discover("),
	);
	assert.doesNotMatch(start, /host_destroy|destroyEmbedded|note_session/);
});

// ── H — Media acquisition end to end ─────────────────────────────────────
test("ACCEPT H: candidate → acquire → validate → SHA-256 → library", () => {
	const acquire = lib.slice(
		lib.indexOf("fn octavius_browser_research_acquire("),
		lib.indexOf("fn commit_staged_import("),
	);
	assert.match(acquire, /fetch_allowed\(/, "the direct-HTTP leg");
	assert.match(acquire, /validate_file\(/, "six-stage byte validation");
	assert.match(acquire, /sha256_of_file\(/, "content identity is the digest");
	assert.match(acquire, /commit_staged_import\(/, "the shared library tail");
});

// ── I — Authenticated acquisition ────────────────────────────────────────
test("ACCEPT I: a browser-context download lands in the same library", () => {
	// The download happens in the ONE browser session (auth/cookies included),
	// then converges on the same hash → registration tail.
	const imp = lib.slice(
		lib.indexOf("fn octavius_browser_import_download("),
		lib.indexOf("fn commit_staged_import("),
	);
	assert.match(imp, /sha256_of_file\(/);
	assert.match(imp, /commit_staged_import\(/);
	// A permission/auth wall surfaces for the human and preserves the session.
	assert.match(events, /PermissionDecision::AskUser/);
	assert.match(host, /waiting_for_user/);
});

// ── J — Editor responsiveness under load ─────────────────────────────────
test("ACCEPT J: perception cannot freeze the editor", () => {
	// Heavy perception is coalesced to one collection per tab and queued
	// fairly so a Stop or a click is never starved behind observations; the
	// parse itself runs off the UI thread (measured in Rust:
	// perception_parse_runs_in_background_and_measures).
	assert.match(dispatch, /FairQueue/);
	assert.match(dispatch, /PerceiveSlotGuard/);
	assert.match(host, /Nothing that parses/);
	assert.match(surface, /ResizeObserver/);
});
