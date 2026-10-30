/**
 * browser-native-events.test.ts
 *
 * Phase 5 (native browser events) and Phase 6 (permission behaviour) are
 * Rust-side capabilities with COM wiring that cannot run in a unit test, so the
 * parts that CAN be pinned are pinned here: the subscriptions exist, the pure
 * policy is the one in `events.rs`, and no path re-introduces the emulations the
 * phase removed (the throwaway download tab, the research URL poll, the
 * permission auto-grant, a second browser).
 *
 * RUN: node --import tsx --test tests/browser-native-events.test.ts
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
const events = readFileSync(
	"../desktop/src-tauri/src/browser/events.rs",
	"utf8",
);
const runtime = `${readFileSync("../desktop/src-tauri/src/browser/runtime.rs", "utf8")}\n${readTree("../desktop/src-tauri/src/browser/runtime")}`;
const researchStart = readFileSync(
	"../desktop/src-tauri/src/browser/research_start.rs",
	"utf8",
);

test("NATIVE EVENTS: every lifecycle event is subscribed on the host", () => {
	// Before Phase 5 nothing was subscribed to any WebView2 event (verified by
	// grep in the checklist). Each one is now wired where the tab is created.
	for (const subscription of [
		"add_NavigationStarting",
		"add_NavigationCompleted",
		"add_DocumentTitleChanged",
		"add_NewWindowRequested",
		"add_DownloadStarting",
		"add_PermissionRequested",
	]) {
		assert.match(
			host,
			new RegExp(subscription),
			`${subscription} is not subscribed: the event layer lost a subscription`,
		);
	}
	assert.match(
		host,
		/subscribe_tab_events\(/,
		"the subscription helper is the one wired at controller creation",
	);
});

test("NATIVE EVENTS: a new window opens as a tab, never an external popup", () => {
	assert.match(
		events,
		/enum NewWindowRoute[\s\S]*?SameBrowser/,
		"the only route is the same BrowserHost",
	);
	assert.match(host, /route_new_window\(/);
	// WebView2 must be told the request is handled, or it opens its own window.
	assert.match(host, /args\.SetHandled\(true\)/);
});

test("NATIVE EVENTS: a download gets a controlled destination before it starts", () => {
	assert.match(host, /SetResultFilePath/);
	assert.match(
		host,
		/downloads::browser_download_root\(\)/,
		"the destination must be the one controlled root",
	);
	assert.match(host, /unique_download_path\(/);
	assert.match(host, /add_StateChanged/);
	// The armed browser dialog is the old emulation; it must be gone.
	assert.doesNotMatch(
		host,
		/Browser\.setDownloadBehavior/,
		"the CDP download-behaviour shim is not the native pipeline",
	);
});

test("DOWNLOADS: no throwaway tab, no filesystem watching", () => {
	const fn = runtime.slice(
		runtime.indexOf("fn download_request_embedded"),
		runtime.indexOf("fn download_request_embedded") + 4000,
	);
	assert.doesNotMatch(
		fn,
		/host\.create_tab\(/,
		"the throwaway-tab emulation is back",
	);
	assert.doesNotMatch(fn, /host\.close_tab\(/);
	assert.doesNotMatch(fn, /directory_snapshot|newest_since/);
	assert.match(
		fn,
		/downloads_snapshot\(\)/,
		"the native registry is the source of a download's truth",
	);
});

test("RESEARCH: the URL wait reads the navigation cache, not CDP polling", () => {
	assert.match(
		researchStart,
		/host\.tab_url\(&tab_id\)/,
		"the results wait must read the event-maintained cache",
	);
	const waitBlock = researchStart.slice(
		researchStart.indexOf("Wait for the results page"),
		researchStart.indexOf("Wait for the results page") + 1800,
	);
	assert.doesNotMatch(
		waitBlock,
		/current_url\(/,
		"the 750 ms URL poll is back",
	);
});

test("PERMISSIONS: sensitive kinds are never auto-allowed; the human decides", () => {
	assert.match(events, /PermissionClass::Sensitive/);
	assert.match(events, /PermissionDecision::AskUser/);
	// camera / microphone / geolocation / clipboard are classified sensitive.
	for (const kind of [
		"microphone",
		"camera",
		"geolocation",
		"clipboard_read",
	]) {
		assert.match(events, new RegExp(kind), `${kind} must be classified`);
	}
	// Native marks the tab as waiting for the human, it does not grant it.
	assert.match(host, /AttentionKind::Permission/);
	assert.match(host, /waiting_for_user/);
});

test("PERMISSIONS: no second browser, no cookie or session transfer", () => {
	// The permission path must never reach for a cookie manager or a second
	// session: the human operates the exact same tab.
	assert.doesNotMatch(
		host,
		/CookieManager|get_CookieManager|AddOrUpdateCookie|CreateCookie/,
		"a cookie manager is a second browser's session management",
	);
	assert.doesNotMatch(
		host,
		/coInitializeEx[\s\S]{0,80}CreateCoreWebView2EnvironmentWithOptions[\s\S]{0,400}CreateCoreWebView2EnvironmentWithOptions/,
		"a second environment would be a second browser",
	);
});

test("CHROME: the panel tracks waiting-for-user without painting banners", () => {
	const window = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	// Surface-only contract: no permission/auth banners painted around
	// Chromium. The handoff itself is unchanged (native marks the tab, the
	// agent run notifies through the Agent X panel, the human acts on the
	// real page); only the painted banner is gone.
	assert.ok(
		!window.includes("permission-banner"),
		"permission banner is back around Chromium",
	);
	assert.ok(
		!window.includes("auth-banner"),
		"auth banner is back around Chromium",
	);
	// ...but the panel still tracks the signal in the view stream.
	assert.match(window, /waitingForUser: host\.waitingForUser === true/);
});
