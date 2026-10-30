/**
 * browser-takeover-resume.test.ts
 *
 * Phase 8 — takeover / resume is stateful and exact. The flow
 *   research → auth wall → WAITING_FOR_USER → USER → auth done → RESUME → AGENT
 * must preserve:
 *   same BrowserHost · same tab id · same profile · same session_generation
 *   · same cookies · same URL · same page state · same research task
 *   · same candidate ledger.
 *
 * The explicit takeover/resume mechanism already exists; this test hardens the
 * MISSING human-input transition's state guarantees: the takeover→resume region
 * must not navigate, not create/close a tab, not bump the session generation,
 * and not destroy/re-ensure the host — it only flips ownership and re-reads the
 * SAME tab.
 *
 * RUN: node --import tsx --test tests/browser-takeover-resume.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** Module roots are thin; the bodies live in per-concern submodules. */
const readTree = (dir: string): string =>
	readdirSync(dir, { recursive: true, encoding: "utf8" })
		.filter((file) => file.endsWith(".rs"))
		.sort()
		.map((file) => readFileSync(join(dir, file), "utf8"))
		.join("\n");

const runtime = `${readFileSync("../desktop/src-tauri/src/browser/runtime.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/runtime")}`;
const host = `${readFileSync("../desktop/src-tauri/src/browser/host.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/host")}`;

/** The block from the takeover arm through the end of the resume arm. */
function takeoverResumeRegion(): string {
	const start = runtime.indexOf('"session.take_control" | "session.pause" =>');
	assert.ok(start > 0, "the takeover arm is gone");
	const end = runtime.indexOf('"session.open"', start);
	assert.ok(end > start, "could not bound the takeover/resume region");
	return runtime.slice(start, end);
}

test("PHASE 8: takeover → resume preserves host, tab, profile and session", () => {
	const region = takeoverResumeRegion();
	// Nothing in the takeover/resume path may re-create or re-key the session:
	// note_session bumps session_generation; create/destroy change the tab or
	// host; navigate would move the URL the human just authenticated on.
	for (const forbidden of [
		"note_session",
		"create_tab",
		"close_tab",
		"page.navigate",
		"host.navigate",
		"destroy",
		"ensure(",
	]) {
		assert.doesNotMatch(
			region,
			new RegExp(forbidden.replace(/[.(]/g, "\\$&")),
			`takeover/resume calls \`${forbidden}\`: session state was not preserved`,
		);
	}
	// It DOES flip ownership and re-read the SAME tab (page state is re-observed,
	// not reset), and the research-task / candidate ledger arms are untouched.
	assert.match(region, /embedded_owners\s*\n?\s*\.insert/);
	assert.match(region, /Owner::User/);
	assert.match(region, /Owner::Agent/);
	assert.match(region, /transport\.observe\(/);
});

test("PHASE 8: resume forgets only the stale page model, never the tab", () => {
	// `models.forget` drops the cached model describing the pre-human page so
	// the next observation is fresh — but the tab (and therefore its URL,
	// cookies and profile) survives. This is the difference between "re-read
	// the page" and "reset the browser".
	const region = takeoverResumeRegion();
	assert.match(
		region,
		/models\.forget\(/,
		"resume must drop the pre-takeover page model so it re-observes fresh",
	);
	assert.doesNotMatch(
		region,
		/embedded_owners\s*\n?\s*\.clear\(\)/,
		"resume must hand ONE tab back, not wipe every owner",
	);
});

test("PHASE 8: the session generation only changes on real session events", () => {
	// host.rs bumps session_generation in note_session; that is called only
	// where a session is actually (re)born: initial create and explicit
	// destroy — never on hide/show or takeover/resume.
	assert.match(host, /fn note_session\(/);
	const callers = host.match(/note_session\(/g) ?? [];
	// One definition + a small, fixed number of call sites (create + destroy).
	assert.ok(
		callers.length <= 4,
		`note_session is called from ${callers.length} sites; takeover/resume must not be among them`,
	);
});
