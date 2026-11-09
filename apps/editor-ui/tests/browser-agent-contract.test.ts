import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** Recursive concatenation of a Rust module tree (roots are thin). */
const readTree = (dir: string): string =>
	readdirSync(dir, { recursive: true, encoding: "utf8" })
		.filter((file) => file.endsWith(".rs"))
		.sort()
		.map((file) => readFileSync(join(dir, file), "utf8"))
		.join("\n");

/** Read a source file; if it was split into a module directory, join the parts. */
const readModule = (rel: string): string => {
	try {
		return readFileSync(rel, "utf8");
	} catch {
		const dir = rel.replace(/\.(ts|tsx)$/, "");
		return readdirSync(dir)
			.filter((f) => /\.(ts|tsx)$/.test(f))
			.sort()
			.map((f) => readFileSync(join(dir, f), "utf8"))
			.join("\n");
	}
};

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
		"octavius_browser_window_minimize",
		"octavius_browser_window_front",
	])
		assert.match(client, new RegExp(command));
	assert.match(client, new RegExp(eventName));
});

test("the client exposes no window verbs for a browser that has no window", () => {
	// The browser is a `WS_CHILD` of the editor window. It cannot be maximized,
	// and "close" is deliberately not a concept: the session must outlive the
	// panel. These three commands used to address a separate top-level browser
	// PROCESS window and every one of them failed at runtime with
	// BROWSER_WINDOW_NOT_READY, so keeping them would keep three dead promises.
	for (const gone of [
		"octavius_browser_window_set_bounds",
		"octavius_browser_window_maximize",
		"octavius_browser_window_close",
	]) {
		assert.equal(
			client.includes(gone),
			false,
			`${gone} addresses a process window the embedded browser does not have`,
		);
	}
});

test("browser client wires the embedded host commands", () => {
	// The child-WebView2 surface: ensure / place / hide-or-show / describe /
	// destroy. `setEmbeddedVisible(false)` is an explicit UI intent (hide
	// button / Window menu close / minimise) — the destroy command must exist
	// here but must never be called from unmount.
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
	const types = readModule("src/features/browser-agent/types.ts");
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

test("PHASE 3: unmounting React does not issue a native hide", () => {
	const surface = readFileSync(
		"src/features/browser-agent/embedded-surface.ts",
		"utf8",
	);
	assert.ok(
		!/void\s+browserService\.setEmbeddedVisible\(false\)/.test(surface),
		"surface cleanup must cancel listeners, not hide the native child",
	);
	const panel = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.ok(
		panel.includes("setEmbeddedVisible(false)"),
		"hiding must remain an explicit UI intent in the panel",
	);
	assert.ok(
		!panel.includes("destroyEmbedded("),
		"explicit close hides; only a direct destroyEmbedded command tears down",
	);
});

test("PHASE 3: stopping Agent X cancels native browser work, never the session", () => {
	const stopHook = readFileSync(
		"src/features/editor/ai/hooks/use-agent-chat.ts",
		"utf8",
	);
	assert.match(stopHook, /browserService\.stop\(\)/);
	assert.ok(
		!stopHook.includes("destroyEmbedded"),
		"Stop must pause the active command, not tear down the browser host",
	);
	assert.ok(
		!stopHook.includes("setEmbeddedVisible(false)"),
		"Stop must not hide the browser from underneath the user",
	);
});

test("PHASE 3: visibility changes keep the session generation, destroy advances it", () => {
	// Post-split: the lifecycle bodies live in the Windows implementation tree.
	const host = readTree(
		"../desktop/src-tauri/src/browser/host/imp/windows_imp",
	);
	const setVisible = host.match(/pub fn set_visible\([\s\S]*?\n\}/)?.[0] ?? "";
	assert.ok(setVisible.length > 0, "set_visible block must be present");
	assert.ok(
		!/note_session\(/.test(setVisible),
		"hide → show must reuse the same session, not look like a restart",
	);
	const destroy =
		host.match(/pub fn destroy\(host: &Arc<Shared>[\s\S]*?\n\}/)?.[0] ?? "";
	assert.ok(destroy.length > 0, "destroy block must be present");
	assert.match(destroy, /note_session\(/);
});
