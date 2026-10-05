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

test("LAYOUT: the page model inspector is opt-in, not the default view", () => {
	assert.match(
		src,
		/useState\(false\)/,
		"showInspector must default to closed — the page is the default surface",
	);
	// Guard the specific decision so a future edit cannot quietly make the
	// inspector the dominant region again.
	assert.ok(
		!/max-h-\[6\d%\]|max-h-\[7\d%\]/.test(src),
		"the inspector must never claim the majority of the window",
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

test("LAYOUT: the browser says what the agent is doing, in one line", () => {
	// The rule above forbids a *pane*. It does not forbid a status line, and one
	// is now required: Agent X spends whole seconds with no visible action (a
	// perception is ~1.4MB of CDP, a scan batch is several of those, a model turn
	// is longer), and a completely still browser under a still cursor reads as
	// hung. "The browser hangs" was reported for what was a quiet round trip.
	//
	// So the constraint is precise: exactly one line, from the existing feed,
	// never a scrollable list.
	assert.match(
		src,
		/useActivity\(\)/,
		"the strip reads the one feed that already knows what Agent X is doing",
	);
	assert.match(
		src,
		/data-testid="agent-activity"/,
		"the strip must render the agent's current activity",
	);
	// One entry, not a list: no `.map(` over activity entries in the strip, and
	// no scrolling region fed by them.
	const strip = src.slice(
		src.indexOf('data-testid="agent-activity"'),
		src.indexOf('data-testid="agent-activity"') + 900,
	);
	assert.ok(
		!/activity\.map\(/.test(strip) && !/activity\.length\s*>\s*\d/.test(strip),
		"the strip shows the newest entry only — a list here is the duplicate pane again",
	);
	assert.ok(
		/truncate/.test(strip),
		"the line must truncate: it is one line, and a wrap would reflow the strip",
	);
});

test("LAYOUT: ownership state is still visible without the inspector", () => {
	// Removing the inspector must not remove the human's ability to see whether
	// they or the agent are driving — that boundary is a safety feature.
	assert.match(
		src,
		/data-testid="status-ownership"/,
		"the status strip must always report who owns the tab",
	);
	assert.match(src, /Take Control/, "takeover stays one click away");
	assert.match(src, /Resume Agent/, "and resuming the agent stays available");
});

test("LAYOUT: the manual controls the inspector needed are reachable", () => {
	// The inspector owns the element-picker and type-into-a-field controls, so
	// hiding it by default must not remove them from the product entirely.
	assert.match(
		src,
		/Page model/,
		"there must be a control that opens the inspector",
	);
	assert.match(
		src,
		/aria-pressed=\{showInspector\}/,
		"the toggle reports its state for assistive tech",
	);
});
