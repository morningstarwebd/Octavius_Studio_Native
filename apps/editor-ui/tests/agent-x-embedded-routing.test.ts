// Agent X embedded-routing regression (production `browser-start` cutover).
//
// Production Agent X runs kept booting the external Chromium worker
// (`browser-start` / `browser-cdp-ready` / `browser-worker-ok` + taskbar icon)
// because the router fell back to the legacy worker whenever the embedded
// host was not live yet. The Rust side now routes every Agent X entry point
// through `agent_browser_request` (embedded only); this file pins the
// editor side of the same contract:
//
//   1. A full browser-first research flow invokes ONLY embedded Tauri
//      commands — never the internal worker-driving entries
//      (`octavius_web_search`, `octavius_media_search`, `octavius_media_fetch`,
//      `octavius_research_extract`).
//   2. The flow opens on a search engine and researches through visible tabs.
//   3. Takeover → resume never navigates, reloads, or touches tabs in between
//      (Cloudflare/auth hard pause: same tab, same session).

import assert from "node:assert/strict";
import { test } from "node:test";

interface BridgeCall {
	command: string;
	args: Record<string, any>;
}

const calls: BridgeCall[] = [];

function wireStatus(overrides: Record<string, any> = {}): Record<string, any> {
	return {
		running: true,
		protocol_version: "1.2",
		session_id: "s-embedded",
		surface_id: "surface-1",
		browser_instance_id: "embedded-webview2",
		profile_id: "profile-1",
		cdp_url: null,
		observation: {
			session_id: "s-embedded",
			surface_id: "surface-1",
			page_state_id: "ps-1",
			active_tab_id: "tab-1",
			owner: "agent",
			url: "https://duckduckgo.com/",
			origin: "https://duckduckgo.com",
			title: "DuckDuckGo",
			loading: false,
			lifecycle: "ready",
			auth_state: "none",
			elements: [],
			relevant_text: "",
			changed_since_previous_state: false,
		},
		...overrides,
	};
}

function embeddedSession(): Record<string, any> {
	return {
		live: true,
		childHandle: 42,
		profileDir: "webview2-profile",
		bounds: { x: 0, y: 0, width: 800, height: 600 },
		visible: true,
		url: "https://duckduckgo.com/",
		title: "DuckDuckGo",
	};
}

function invokeMock(command: string, args?: Record<string, any>): Promise<any> {
	calls.push({ command, args: args ?? {} });
	switch (command) {
		case "octavius_browser_open":
		case "octavius_browser_status":
			return Promise.resolve(wireStatus());
		case "octavius_browser_list_sessions":
			return Promise.resolve([wireStatus()]);
		case "octavius_browser_command":
			return Promise.resolve({});
		case "octavius_browser_perceive":
			return Promise.resolve({});
		case "octavius_browser_act":
			return Promise.resolve({});
		case "octavius_browser_authorize":
			return Promise.resolve(`auth-${calls.length}-token-000000000000000000000000`);
		case "octavius_browser_import_download":
			return Promise.resolve({ id: "asset-1" });
		case "octavius_browser_add_to_timeline":
			return Promise.resolve({ clipId: "clip-1" });
		case "octavius_browser_close":
		case "octavius_browser_clear_session":
		case "octavius_browser_host_set_visible":
		case "octavius_browser_host_destroy":
			return Promise.resolve(true);
		case "octavius_browser_stop":
			return Promise.resolve(true);
		case "octavius_browser_host_ensure":
		case "octavius_browser_host_session_info":
			return Promise.resolve(embeddedSession());
		case "octavius_browser_host_runtime_version":
			return Promise.resolve("140.0.0.0");
		case "octavius_browser_host_set_bounds":
			return Promise.resolve({
				bounds: { x: 0, y: 0, width: 800, height: 600 },
				visible: true,
			});
		default:
			return Promise.reject(new Error(`UNEXPECTED-COMMAND: ${command}`));
	}
}

const internals = {
	invoke: invokeMock,
	transformCallback: (callback: Function): number => 1,
	unregisterCallback: (_id: number): void => undefined,
};

(globalThis as any).window ??= {};
(globalThis as any).window.__TAURI_INTERNALS__ = internals;
Object.defineProperty(globalThis, "__TAURI_INTERNALS__", {
	configurable: true,
	value: internals,
});

let servicePromise: Promise<any> | null = null;
function getService(): Promise<any> {
	servicePromise ??= import(
		"../src/features/browser-agent/browser-agent-client"
	).then((mod) => mod.browserService);
	return servicePromise;
}

/** Tauri commands the embedded path is allowed to invoke. */
const EMBEDDED_ALLOWLIST: ReadonlySet<string> = new Set([
	"octavius_browser_open",
	"octavius_browser_close",
	"octavius_browser_clear_session",
	"octavius_browser_command",
	"octavius_browser_perceive",
	"octavius_browser_act",
	"octavius_browser_stop",
	"octavius_browser_status",
	"octavius_browser_list_sessions",
	"octavius_browser_authorize",
	"octavius_browser_import_download",
	"octavius_browser_add_to_timeline",
	"octavius_browser_host_ensure",
	"octavius_browser_host_set_bounds",
	"octavius_browser_host_set_visible",
	"octavius_browser_host_session_info",
	"octavius_browser_host_destroy",
	"octavius_browser_host_runtime_version",
]);

/**
 * Internal entries that drive the legacy external-Chrome worker. No Agent X
 * browser flow may invoke them: `web_search`/`media_search` boot the worker
 * (`browser-start`), and research/fetch do the same for extraction/download.
 */
const WORKER_DRIVING_COMMANDS: ReadonlySet<string> = new Set([
	"octavius_web_search",
	"octavius_media_search",
	"octavius_media_fetch",
	"octavius_research_extract",
]);

function innerTypes(): string[] {
	return calls
		.filter((c) => c.command === "octavius_browser_command")
		.map((c) => String(c.args?.command?.type ?? "?"));
}

test("browser-first flow uses only embedded commands (never the worker entries)", async () => {
	calls.length = 0;
	const browserService = await getService();

	// Open → search engine → perceive → interact → candidate tabs → perceive.
	await browserService.open();
	await browserService.navigate("https://duckduckgo.com/?q=city+skyline+footage");
	await browserService.perceive({ level: 2, intent: "search" });
	await browserService.clickRef("e1", "ps-1");
	await browserService.act("type", { ref: "e1", text: "city skyline footage", pageStateId: "ps-1" });
	await browserService.press("Enter");
	await browserService.perceive({ level: 2, intent: "search" });
	await browserService.createTab("https://www.pexels.com/search/city%20skyline/");
	await browserService.createTab("https://pixabay.com/videos/search/city-skyline/");
	await browserService.listTabs();
	await browserService.switchTab("tab-2");
	await browserService.perceive({ level: 2, intent: "media_research" });
	await browserService.observe();
	await browserService.scroll(0, 400);
	await browserService.back();
	await browserService.forward();
	await browserService.reload();
	await browserService.closeTab("tab-3");

	// Takeover → resume → re-perceive (auth hard pause).
	await browserService.takeControl();
	await browserService.resume();
	await browserService.perceive({ level: 2, intent: "auth" });

	// Host surface + session introspection.
	await browserService.ensureEmbedded();
	await browserService.setEmbeddedBounds(0, 0, 800, 600);
	await browserService.setEmbeddedVisible(true);
	await browserService.embeddedSession();
	await browserService.sessions();
	await browserService.status();

	assert.ok(calls.length > 20, "the flow must actually drive the browser");
	for (const call of calls) {
		assert.ok(
			EMBEDDED_ALLOWLIST.has(call.command),
			`${call.command} is not an embedded command — the flow left the WebView2 path`,
		);
		assert.ok(
			!WORKER_DRIVING_COMMANDS.has(call.command),
			`${call.command} drives the legacy external-Chrome worker`,
		);
	}
});

test("research starts on a search engine, not a provider site", async () => {
	calls.length = 0;
	const browserService = await getService();
	await browserService.open();
	await browserService.navigate("https://duckduckgo.com/?q=city+skyline+footage");

	const navigations = calls.filter(
		(c) =>
			c.command === "octavius_browser_command" &&
			c.args?.command?.type === "page.navigate",
	);
	assert.ok(navigations.length >= 1, "the flow must navigate somewhere");
	const firstUrl = String(navigations[0].args.command.url ?? "");
	assert.ok(
		/duckduckgo\.com|bing\.com|google\.com/.test(firstUrl),
		`first navigation must be a search engine, got: ${firstUrl}`,
	);
	assert.ok(
		!/pexels\.com|pixabay\.com/.test(firstUrl),
		`must not jump straight to a provider site, got: ${firstUrl}`,
	);
});

test("takeover hard pause: nothing navigates between take_control and resume", async () => {
	calls.length = 0;
	const browserService = await getService();
	await browserService.open();
	await browserService.navigate("https://www.pexels.com/search/city%20skyline/");
	await browserService.takeControl();
	// The human verifies Cloudflare here. The agent must not touch the page.
	await browserService.resume();
	await browserService.perceive({ level: 2, intent: "auth" });

	const types = innerTypes();
	const takeIndex = types.indexOf("session.take_control");
	const resumeIndex = types.indexOf("session.resume");
	assert.ok(takeIndex >= 0, "take_control must be issued");
	assert.ok(resumeIndex > takeIndex, "resume must follow take_control");
	const between = types.slice(takeIndex + 1, resumeIndex);
	for (const forbidden of [
		"page.navigate",
		"page.reload",
		"page.back",
		"page.forward",
		"tab.create",
		"tab.close",
		"tab.switch",
	]) {
		assert.ok(
			!between.includes(forbidden),
			`${forbidden} between take_control and resume retries the challenged tab`,
		);
	}
});

test("no browser command vanishes: every invoked command settles", async () => {
	calls.length = 0;
	const browserService = await getService();
	// Each of these must resolve (or reject loudly) — never hang on a lost
	// TAURI callback while the agent continues as if nothing happened.
	await browserService.open();
	await browserService.navigate("https://duckduckgo.com/");
	await browserService.observe();
	await browserService.perceive({ level: 1, intent: "generic" });
	await browserService.pause();
	assert.ok(
		calls.some((c) => c.command === "octavius_browser_open"),
		"open must be issued",
	);
	assert.ok(
		calls.some((c) => c.command === "octavius_browser_perceive"),
		"perceive must be issued",
	);
});

test("runtime version probe answers without creating anything", async () => {
	calls.length = 0;
	const browserService = await getService();
	// The discriminator for a dead browser: present runtime vs broken call.
	// Must resolve through the embedded allowlist, never the worker entries.
	const version = await browserService.runtimeVersion();
	assert.ok(version.length > 0, "a runtime version must be reported");
	assert.deepEqual(
		calls.map((c) => c.command),
		["octavius_browser_host_runtime_version"],
	);
});
