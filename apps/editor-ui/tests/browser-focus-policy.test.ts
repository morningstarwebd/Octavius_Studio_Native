/**
 * browser-focus-policy.test.ts
 *
 * Phase 9 — a consolidated NATIVE focus policy: show / restore / tab switch
 * all leave the browser focused. React never fakes focus; the HWND +
 * WebView2 controller do it (`focus_child` → MoveFocus + SetFocus). The
 * geometry contract (region.rs DPI + embedded-surface ResizeObserver /
 * devicePixelRatio loop) is deliberately left alone.
 *
 * RUN: node --import tsx --test tests/browser-focus-policy.test.ts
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

const host = `${readFileSync("../desktop/src-tauri/src/browser/host.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/host")}`;
const lib = `${readFileSync("../desktop/src-tauri/src/lib.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/commands")}`;
const region = readFileSync(
	"../desktop/src-tauri/src/browser/region.rs",
	"utf8",
);
const surface = readFileSync(
	"src/features/browser-agent/embedded-surface.ts",
	"utf8",
);

/** Slice a function body from `fn NAME(` to the next top-level `fn `. */
function body(src: string, name: string): string {
	const anchor = `fn ${name}(`;
	const start = src.indexOf(anchor);
	assert.ok(start >= 0, `${name} not found`);
	const rest = src.slice(start);
	const end = rest.indexOf("\n    fn ") ?? -1;
	return end > 0 ? rest.slice(0, end) : rest;
}

test("PHASE 9: the native focus primitive is MoveFocus + a real SetFocus", () => {
	assert.match(host, /fn focus_child\(/);
	const fn = body(host, "focus_child");
	assert.match(fn, /MoveFocus\(/, "the controller must move focus natively");
	assert.match(fn, /SetFocus\(/, "the child HWND must receive real focus");
});

test("PHASE 9: a show also focuses the page (restore leaves it focused)", () => {
	// apply_visible(visible=true) is the show/restore transition. Without the
	// focus call a restored browser paints but the next keypress goes to the
	// editor — the exact bug Phase 9 fixes.
	const fn = body(host, "apply_visible");
	assert.match(fn, /if visible \{[\s\S]*?focus_child\(/);
});

test("PHASE 9: a tab switch focuses the newly active tab", () => {
	// Both the switch command path and the controller-create path focus the
	// child so the active tab is always the focused one.
	const switches = host.match(/focus_child\(/g) ?? [];
	assert.ok(
		switches.length >= 3,
		`focus_child is only called ${switches.length}×; show + switch + focus_active_tab must each reach it`,
	);
	// The public focus command delegates to the browser backend, which focuses
	// the browser's own hosted window. The backend is named after the substrate,
	// so the assertion is on the contract rather than one substrate's module name.
	assert.match(host, /pub fn focus_active_tab\(/);
	assert.match(
		host,
		/chromium_host::focus_active_tab\(/,
		"focus must reach the browser backend's focus primitive",
	);
});

test("PHASE 9: the geometry contract is untouched (no React focus hack)", () => {
	// Region (native DPI / placement) and the surface geometry loop survive.
	assert.match(region, /scale factor|DPI/i);
	assert.match(surface, /ResizeObserver/);
	assert.match(surface, /devicePixelRatio/);
	// React never fakes keyboard focus on the browser surface.
	const window = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.doesNotMatch(
		window,
		/\.focus\(\)/,
		"the panel must not fake focus; the native host owns it",
	);
});

test("PHASE 9.2: no window command targets a removed Chromium process handle", () => {
	// The dead Phase 1.4 commands addressed an external Chromium HWND. They are
	// repaired to operate on the embedded child, and nothing resolves a process
	// handle for a browser that no longer exists.
	const lib = `${readFileSync("../desktop/src-tauri/src/lib.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/commands")}`;
	const front = lib.slice(
		lib.indexOf("fn octavius_browser_window_front("),
		lib.indexOf("fn octavius_browser_window_minimize("),
	);
	assert.match(front, /focus_active_tab\(/, "front must focus the active tab");
	assert.doesNotMatch(
		front,
		/GetWindowThreadProcessId|chrome\.exe|process[_]?handle|FindWindow/i,
		"front resolved a process window handle for the removed Chromium",
	);
	// There is deliberately no set_window/maximize/close pair for the child.
	assert.doesNotMatch(
		lib,
		/fn octavius_browser_window_(maximize|close|set_window)/,
		"a window command for a title bar the child does not have is dead code",
	);
});
