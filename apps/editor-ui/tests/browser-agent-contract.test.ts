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

/**
 * The wiring contract for a bridge command is stronger than "the name appears
 * somewhere in the file": the name has to be an *argument to invokeNative*.
 * A name that only ever appears in prose or in a comment is not a wire, and a
 * bare substring assertion cannot tell the two apart.
 */
function invokesNative(name: string): RegExp {
	return new RegExp(`invokeNative(?:<[^>]*>)?\\s*\\(\\s*"${name}"`);
}

/** Likewise for an event: the name has to be what we actually subscribe to. */
function listensTo(name: string): RegExp {
	return new RegExp(`listenNativeEvent(?:<[^>]*>)?\\s*\\(\\s*"${name}"`);
}

test("browser client invokes the research bridge by its exact wire name", () => {
	// The research coordinator is the Agent X first-research path. These eight
	// are the only way a research task advances, discovers, reports progress,
	// escalates a wall, recovers, declares its asset goal and acquires a
	// candidate. Renaming any of them on the Rust side is a silent break here,
	// because the agent tool names are the SHORT form (`browser_research_*`)
	// and do not appear in the client at all — only the bridge name does.
	for (const command of [
		"octavius_browser_research_start",
		"octavius_browser_research_expand",
		"octavius_browser_research_discover",
		"octavius_browser_research_status",
		"octavius_browser_research_takeover",
		"octavius_browser_research_resume",
		"octavius_browser_research_fulfill",
		"octavius_browser_research_acquire",
	])
		assert.match(client, invokesNative(command));
});

test("the atomic surface placement and its geometry proof are both wired", () => {
	// `set_surface` replaced the old set_bounds + set_visible pair, so a React
	// mount cannot be observed showing the browser against the previous
	// rectangle. `geometry_proof` is deliberately a *separate* call: set_surface
	// answers "what did you apply?" (our own bookkeeping) while the proof answers
	// "where is the child window, according to Windows?". Comparing a number
	// against itself always agrees, which is how a placement bug stayed invisible.
	for (const command of [
		"octavius_browser_host_set_surface",
		"octavius_browser_host_geometry_proof",
	])
		assert.match(client, invokesNative(command));
});

test("the host state and tab event streams are subscribed by name", () => {
	// `browser-host-state` is what makes host visibility event-driven rather than
	// a one-shot snapshot a panel can go stale on; `browser-tab-event` exists for
	// the *failure* path of tab creation, which otherwise produced a rejected
	// promise the user cannot tell from a request still in flight.
	assert.match(client, listensTo("octavius://browser-host-state"));
	assert.match(client, listensTo("octavius://browser-tab-event"));
});
