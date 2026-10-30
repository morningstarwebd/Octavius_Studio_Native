/**
 * browser-window-state.test.ts
 *
 * The Window menu tick follows the REAL native window, not just the React
 * store: the user can minimize or close the Chromium window behind React's
 * back through its own title-bar buttons, and a store-only tick would then
 * lie forever. This pins the whole native-to-React sync chain.
 *
 * RUN: node --import tsx --test tests/browser-window-state.test.ts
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
	readdirSync(dir, { recursive: true, encoding: "utf8" })
		.filter((file) => file.endsWith(".rs"))
		.sort()
		.map((file) => readFileSync(join(dir, file), "utf8"))
		.join("\n");

const lib = `${read(`${RUST}/lib.rs`)}\n${read(`${RUST}/app.rs`)}\n${readTree(`${RUST}/commands`)}`;
const host = `${read(`${RUST}/browser/host.rs`)}\n${readTree(`${RUST}/browser/host`)}`;
const native = readTree(`${RUST}/browser/chromium_host`);
const client = read(`${PANEL}/browser-agent-client.ts`);
const windowSrc = read(`${PANEL}/browser-agent-window.tsx`);

const CMD = "octavius_browser_host_window_state";

test("WINDOW-STATE: native reports exists/visible/minimized, not just visible", () => {
	// IsWindowVisible alone cannot see a minimize (an iconic window keeps
	// WS_VISIBLE), so the query must consult IsIconic too.
	assert.match(native, /pub fn native_window_state/);
	assert.match(native, /IsIconic/);
	assert.match(native, /pub struct NativeWindowState/);
});

test("WINDOW-STATE: the command is defined and registered", () => {
	// The literal name is asserted deliberately: the contract test must
	// name the surface it proves, not a pattern that could match a
	// neighbour (`set_visible` is one word away from `window_state`).
	assert.match(lib, new RegExp(`fn ${CMD}\\(`));
	assert.match(lib, new RegExp(`${CMD},`));
	assert.match(host, /pub fn native_window_state\(/);
});

test("WINDOW-STATE: showing restores an externally minimized window", () => {
	// SW_SHOW will not un-minimize an iconic window; the show path must
	// reach for SW_RESTORE or a taskbar-minimized browser never comes back.
	assert.match(native, /SW_RESTORE/);
});

test("WINDOW-STATE: the client and panel use the command", () => {
	// The quoted literal is the bridge-wiring gate's proof form: an entry
	// must name a contract test that names the surface.
	assert.match(
		client,
		new RegExp(`["'\`]${CMD}["'\`]`),
		`client must invoke "${CMD}"`,
	);
	assert.match(windowSrc, /nativeWindowState\(\)/);
	assert.match(windowSrc, /setInterval/);
});
