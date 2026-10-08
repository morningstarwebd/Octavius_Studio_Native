/**
 * browser-workspace-layout.test.ts
 *
 * The workspace had the proportions of an agent console with a browser in it:
 * a fixed 38% for the real WebView2 child window, and the remaining ~62% given
 * to a PageModel table plus a second Agent activity pane. But the Agent X
 * conversation already sits beside the editor, so the user was looking at two
 * views of the same run while the thing they actually opened — the web page —
 * got a third of the space.
 *
 * These tests pin the composition rules as source contracts, because layout is
 * a property of the rendered classes rather than of any exported function.
 *
 * RUN: node --import tsx --test tests/browser-workspace-layout.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const src = readFileSync(
	"src/features/browser-agent/browser-agent-window.tsx",
	"utf8",
);

/** The `className` on the embedded surface element. */
function surfaceClasses(): string {
	const match = src.match(
		/data-testid="embedded-browser-surface"[\s\S]{0,400}?className="([^"]+)"/,
	);
	assert.ok(match, "the embedded surface element must still exist");
	return match[1];
}

test("LAYOUT: the real page fills the space, it does not take a fixed minority", () => {
	const classes = surfaceClasses();
	assert.ok(
		!/h-\[\d+%]/.test(classes),
		`the surface must not have a fixed height percentage (got ${classes}) — the page is the browser, so it grows to fill what chrome leaves`,
	);
	assert.match(
		classes,
		/flex-1/,
		"the surface must grow to fill the remaining height",
	);
	assert.match(
		classes,
		/min-h-0/,
		"it must be allowed to shrink below content size",
	);
});

test("LAYOUT: there is no inspector to be opt-in or default", () => {
	// Surface-only contract: the PageModel inspector no longer exists in the
	// browser workspace at all — nothing to default open or closed.
	assert.ok(
		!/showInspector|Page model|GroupedElements|EntityList|DiffStrip/.test(
			src,
		),
		"inspector chrome is back in the workspace",
	);
});

test("LAYOUT: React chrome is never placed over the native child window", () => {
	// The WebView2 is a real WS_CHILD HWND, not a DOM node. Anything painted on
	// top of it renders *behind* it, so overlays and absolute positioning over
	// the surface are the wrong composition and must not come back.
	const overlay = src.match(
		/absolute[^\n]*\n?[^\n]*embedded-browser-surface|embedded-browser-surface[\s\S]{0,200}?absolute/,
	);
	assert.equal(
		overlay,
		null,
		"nothing may be absolutely positioned over the native viewport — sibling regions only",
	);
});

test("LAYOUT: the duplicate Agent activity pane is gone from the workspace", () => {
	// Agent X's conversation and activity already live in the panel beside the
	// editor. A second copy inside the browser window showed the user the same
	// run twice and made the workspace read as an agent console.
	assert.ok(
		!/Agent activity/.test(src),
		"the in-workspace Agent activity pane is removed — it duplicates the Agent X panel",
	);
});

test("LAYOUT: no status strip around the native surface", () => {
	// Surface-only contract: Agent X status lives in the Agent X panel, not
	// around Chromium. No activity line, no ownership strip, nothing that
	// reads as a second browser toolbar.
	for (const marker of [
		"useActivity()",
		'data-testid="agent-activity"',
		'data-testid="status-ownership"',
		"Take Control",
		"Resume Agent",
	]) {
		assert.ok(
			!src.includes(marker),
			`wrapper UI reappeared around Chromium: ${marker}`,
		);
	}
});

test("LAYOUT: takeover needs no painted controls", () => {
	// Takeover is automatic: native input hooks promote the human the moment
	// real Chromium input lands outside the agent's suppression window, and
	// resume is agent-driven. Painting ownership badges and buttons around
	// Chromium would rebuild the wrapper this contract removes.
	assert.ok(
		!src.includes("ownershipView"),
		"ownership display logic is back in the surface",
	);
	assert.ok(
		!src.includes("Take Control") && !src.includes("Resume Agent"),
		"takeover buttons are back around Chromium",
	);
});

test("LAYOUT: no inspector chrome around the native surface", () => {
	// Surface-only contract: no PageModel inspector, element picker, or
	// type-into-field controls painted around Chromium. Agent X tooling
	// (perceive/act/type) lives in agent tools; the surface shows Chromium.
	for (const marker of [
		"Page model",
		"showInspector",
		"GroupedElements",
		"Type into selected element",
	]) {
		assert.ok(
			!src.includes(marker),
			`inspector UI reappeared around Chromium: ${marker}`,
		);
	}
});
