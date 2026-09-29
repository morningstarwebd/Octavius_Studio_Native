import {
	invokeNative,
	listenNativeEvent,
} from "@/features/editor/bridge/native-event-bridge";
import type {
	BrowserCommandResult,
	BrowserObservation,
	BrowserStatus,
} from "./types";

interface BrowserWireObservation {
	session_id: string;
	surface_id: string;
	page_state_id: string;
	active_tab_id: string;
	owner: "agent" | "user";
	url: string;
	origin: string;
	title: string;
	loading: boolean;
	lifecycle: BrowserObservation["lifecycle"];
	auth_state: BrowserObservation["authState"];
	elements: Array<{
		id: string;
		role: string;
		name: string;
		value?: string;
		credential?: boolean;
		enabled: boolean;
		visible: boolean;
	}>;
	relevant_text: string;
	changed_since_previous_state: boolean;
	trust?: BrowserObservation["trust"];
	delta?: BrowserObservation["delta"];
}

interface BrowserWireStatus {
	running: boolean;
	protocol_version: string;
	session_id: string | null;
	surface_id: string | null;
	browser_instance_id: string | null;
	profile_id: string | null;
	cdp_url: string | null;
	observation: BrowserWireObservation | null;
}

function observation(value: BrowserWireObservation): BrowserObservation {
	return {
		sessionId: value.session_id,
		surfaceId: value.surface_id,
		pageStateId: value.page_state_id,
		activeTabId: value.active_tab_id,
		owner: value.owner,
		url: value.url,
		origin: value.origin,
		title: value.title,
		loading: value.loading,
		lifecycle: value.lifecycle,
		authState: value.auth_state,
		elements: value.elements,
		relevantText: value.relevant_text,
		changedSincePreviousState: value.changed_since_previous_state,
		trust: "untrusted-web-content",
		delta: value.delta,
	};
}

function shellError(): Error {
	// invokeNative returns null only when __TAURI_INTERNALS__ is absent, i.e.
	// this page is NOT inside the Tauri webview (plain browser on localhost,
	// stale shell, broken injection). Name that directly: every downstream
	// "unavailable" symptom (browser, web search, native import) shares it.
	return new Error(
		"BROWSER_NOT_READY: this page is not running inside the Tauri shell " +
			"(no window.__TAURI_INTERNALS__). Open the Octavius Studio desktop app " +
			"instead of localhost in a regular browser. " +
			"DevTools check: !!window.__TAURI_INTERNALS__ should be true; " +
			"look for the '[native] boot ping ok' console line on startup.",
	);
}

function status(value: BrowserWireStatus): BrowserStatus {
	return {
		running: value.running,
		protocolVersion: value.protocol_version,
		sessionId: value.session_id,
		surfaceId: value.surface_id,
		browserInstanceId: value.browser_instance_id,
		profileId: value.profile_id,
		cdpUrl: value.cdp_url,
		observation: value.observation ? observation(value.observation) : null,
	};
}

async function command(
	value: Record<string, unknown>,
): Promise<BrowserCommandResult> {
	const pending = invokeNative<{
		observation?: BrowserWireObservation;
		download?: BrowserCommandResult["download"];
		tabs?: string[];
	}>("octavius_browser_command", { command: value });
	if (!pending)
		if (!pending) throw shellError();
	const result = await pending;
	return {
		...result,
		observation: result.observation
			? observation(result.observation)
			: undefined,
	};
}

export const browserService = {
	status: async (): Promise<BrowserStatus> => {
		const pending = invokeNative<BrowserWireStatus>("octavius_browser_status");
		if (!pending) throw shellError();
		return status(await pending);
	},
	open: async (): Promise<BrowserStatus> => {
		const pending = invokeNative<BrowserWireStatus>("octavius_browser_open");
		if (!pending) throw shellError();
		return status(await pending);
	},
	close: () =>
		invokeNative<boolean>("octavius_browser_close") ?? Promise.resolve(false),
	clearSession: () =>
		invokeNative<boolean>("octavius_browser_clear_session") ??
		Promise.resolve(false),
	sessions: async (): Promise<BrowserStatus[]> => {
		const pending = invokeNative<BrowserWireStatus[]>(
			"octavius_browser_list_sessions",
		);
		if (!pending) return [];
		return (await pending).map(status);
	},
	stop: () =>
		invokeNative<boolean>("octavius_browser_stop") ?? Promise.resolve(false),
	setWindowBounds: (x: number, y: number, width: number, height: number) =>
		invokeNative<boolean>("octavius_browser_window_set_bounds", {
			x,
			y,
			width,
			height,
		}) ?? Promise.resolve(false),
	minimize: () =>
		invokeNative<boolean>("octavius_browser_window_minimize") ??
		Promise.resolve(false),
	maximize: () =>
		invokeNative<boolean>("octavius_browser_window_maximize") ??
		Promise.resolve(false),
	closeWindow: () =>
		invokeNative<boolean>("octavius_browser_window_close") ??
		Promise.resolve(false),
	bringToFront: () =>
		invokeNative<boolean>("octavius_browser_window_front") ??
		Promise.resolve(false),
	navigate: (url: string) => command({ type: "page.navigate", url }),
	observe: () => command({ type: "page.observe" }),
	click: (elementId: string, authorizationToken?: string, ref?: { pageStateId: string }) =>
		command({ type: "input.click", element_id: elementId, authorizationToken, ref }),
	type: (elementId: string, text: string, authorizationToken?: string, ref?: { pageStateId: string }) =>
		command({
			type: "input.type",
			element_id: elementId,
			text,
			authorizationToken,
			ref,
		}),
	press: (key: string) => command({ type: "input.press", key }),
	scroll: (deltaX: number, deltaY: number) =>
		command({ type: "input.scroll", delta_x: deltaX, delta_y: deltaY }),
	back: () => command({ type: "page.back" }),
	forward: () => command({ type: "page.forward" }),
	reload: () => command({ type: "page.reload" }),
	createTab: (url?: string) => command({ type: "tab.create", url }),
	listTabs: () => command({ type: "tab.list" }),
	switchTab: (tabId: string) => command({ type: "tab.switch", tab_id: tabId }),
	closeTab: (tabId: string) => command({ type: "tab.close", tab_id: tabId }),
	takeControl: () => command({ type: "session.take_control" }),
	resume: () => command({ type: "session.resume" }),
	pause: () => command({ type: "session.pause" }),
	download: (url: string, filename: string, authorizationToken?: string) =>
		command({ type: "download.request", url, filename, authorizationToken }),
	authorize: async (actionType: string, targetId: string): Promise<string> => {
		const pending = invokeNative<string>("octavius_browser_authorize", {
			actionType,
			targetId,
		});
		if (!pending) throw shellError();
		return pending;
	},
	importDownload: (downloadId: string, expectedRevision?: number) =>
		invokeNative<unknown>("octavius_browser_import_download", {
			downloadId,
			expectedRevision,
		}) ?? Promise.resolve(null),
	addToTimeline: (
		downloadId: string,
		targetTrackId?: string,
		dropTimeMs?: number,
		expectedRevision?: number,
	) =>
		invokeNative<unknown>("octavius_browser_add_to_timeline", {
			downloadId,
			targetTrackId,
			dropTimeMs,
			expectedRevision,
		}) ?? Promise.resolve(null),
	listen: (handler: (payload: BrowserObservation) => void) =>
		listenNativeEvent<BrowserWireObservation>(
			"octavius://browser-event",
			(payload) => handler(observation(payload)),
		),
};
