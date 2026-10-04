import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const client = readFileSync(
	"src/features/browser-agent/browser-agent-client.ts",
	"utf8",
);
const tools = readFileSync(
	"src/features/editor/ai/tools/browser-tools.ts",
	"utf8",
);
const eventName = "octavius://browser-event";

test("browser client wires the controlled same-session commands", () => {
	for (const command of [
		"octavius_browser_status",
		"octavius_browser_open",
		"octavius_browser_close",
		"octavius_browser_command",
		"octavius_browser_stop",
		"octavius_browser_authorize",
		"octavius_browser_list_sessions",
		"octavius_browser_clear_session",
		"octavius_browser_window_set_bounds",
		"octavius_browser_window_minimize",
		"octavius_browser_window_maximize",
		"octavius_browser_window_close",
		"octavius_browser_window_front",
	])
		assert.match(client, new RegExp(command));
	assert.match(client, new RegExp(eventName));
});

test("browser client wires the embedded host commands", () => {
	// The child-WebView2 surface: ensure / place / hide-or-show / describe /
	// destroy. `setEmbeddedVisible(false)` is what a React unmount calls — the
	// destroy command must exist here but must never be called from unmount.
	for (const command of [
		"octavius_browser_host_ensure",
		"octavius_browser_host_set_bounds",
		"octavius_browser_host_set_visible",
		"octavius_browser_host_session_info",
		"octavius_browser_host_destroy",
	])
		assert.match(client, new RegExp(command));
});

test("browser tools expose constrained operations without arbitrary JavaScript", () => {
	for (const name of [
		"browser_open",
		"browser_navigate",
		"browser_observe",
		"browser_click",
		"browser_type",
		"browser_press",
		"browser_scroll",
		"browser_new_tab",
		"browser_switch_tab",
		"browser_close_tab",
		"browser_take_control",
		"browser_resume",
		"browser_download",
	])
		assert.match(tools, new RegExp(name));
	assert.doesNotMatch(
		tools,
		/browser_eval|browser_execute_script|browser_run_code/,
	);
	assert.match(tools, /z\.string\(\)\.url\(\)/);
});

test("tab tools drive the same-session worker protocol", () => {
	assert.match(tools, /switchTab/);
	assert.match(tools, /closeTab/);
	assert.match(tools, /createTab/);
	assert.match(client, /tab\.switch/);
	assert.match(client, /tab\.close/);
	assert.match(client, /tab\.create/);
});

test("browser observations are tagged untrusted with stale-ref support", () => {
	const types = readFileSync("src/features/browser-agent/types.ts", "utf8");
	assert.match(types, /untrusted-web-content/);
	assert.match(types, /pageStateId/);
	assert.match(tools, /pageStateId/);
});
