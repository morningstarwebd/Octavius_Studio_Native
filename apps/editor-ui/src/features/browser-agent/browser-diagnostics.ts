import { invokeNative } from "@/features/editor/bridge/native-event-bridge";

/**
 * Permanent browser diagnostics — frontend half.
 *
 * Renders REAL native state from `octavius_browser_diag_snapshot`
 * (process, CDP, window, last error) plus the correlated event ring from
 * `octavius_browser_diag_events`. Never derives browser truth from the
 * Window-menu checkbox or React workspace visibility.
 */

export interface BrowserDiagRecord {
	ts: string;
	level: string;
	subsystem: string;
	event: string;
	launchId: string;
	detail: string;
}

export interface BrowserNativeSnapshot {
	launchId: string | null;
	exe: string | null;
	pid: number;
	port: number;
	profileDir: string | null;
	processAlive: boolean;
	exitCode: number | null;
	cdpReady: boolean;
	cdpError: string | null;
	browserVersion: string | null;
	hwnd: number | null;
	visible: boolean;
	live: boolean;
	lastError: string | null;
	lastEnsureMs: number;
	sessionGeneration: number;
}

export interface BrowserDiagSnapshot {
	snapshot: BrowserNativeSnapshot;
	events: BrowserDiagRecord[];
	lastFailure: BrowserDiagRecord | null;
	tracePath: string;
}

function newRequestId(): string {
	return `r-${Date.now().toString(36)}-${Math.floor(Math.random() * 0xffff).toString(36)}`;
}

export async function fetchDiagSnapshot(): Promise<BrowserDiagSnapshot | null> {
	const pending = invokeNative<BrowserDiagSnapshot>(
		"octavius_browser_diag_snapshot",
	);
	if (!pending) return null;
	return pending;
}

export async function fetchDiagEvents(filter?: {
	subsystem?: string;
	launchId?: string;
	limit?: number;
}): Promise<{ events: BrowserDiagRecord[]; tracePath: string } | null> {
	const pending = invokeNative<{ events: BrowserDiagRecord[]; tracePath: string }>(
		"octavius_browser_diag_events",
		{
			subsystem: filter?.subsystem ?? null,
			// Tauri v2 maps this onto the Rust `launch_id` parameter automatically;
			// sending snake_case here would be silently dropped.
			launchId: filter?.launchId ?? null,
			limit: filter?.limit ?? 200,
		},
	);
	if (!pending) return null;
	return pending;
}

/** Correlation IDs for one manual ensure call (entry + request). */
export function newEnsureCorrelation(entry = "manual-ui"): {
	entry: string;
	requestId: string;
} {
	return { entry, requestId: newRequestId() };
}
